package us.ninosh.pidash;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.HttpAuthHandler;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.window.OnBackInvokedDispatcher;


/** The Raspberry Pi's own dashboard as an app: the page is loaded straight from the Pi, from whichever of its addresses
 * this phone reaches, so nothing sits between the phone and the Pi but the network they share. */
public class MainActivity extends Activity {
    private static final String PREFS = "pi-dash";
    private static final String KEY_PAGE = "page";
    private static final String KEY_LAN = "lan";
    private static final String KEY_USER = "user";
    private static final String KEY_PASS = "pass";
    private static final long RETRY_MS = 4000;

    private final Handler ui = new Handler(Looper.getMainLooper());
    private SharedPreferences prefs;
    private WebView web;
    private TextView status;
    private String origin; // the address the page stands on; null while none answers
    private boolean looking; // a probe round is in flight
    private boolean sentSaved; // the saved password went out for this page and may have been refused
    private int topInset; // the status bar's height in pixels; the page draws under it and keeps its own content clear
    private final Mic mic = new Mic(this, () -> origin);

    @Override
    @SuppressLint("SetJavaScriptEnabled") // the dashboard is a wasm app: it does nothing without script
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = getSharedPreferences(PREFS, MODE_PRIVATE);
        FrameLayout root = new FrameLayout(this);
        root.setBackgroundColor(getColor(R.color.bg));
        // The page runs under the status bar, so the top inset is not padding here: it is handed to the page, which
        // keeps its own content clear of it. The sides, the navigation bar and the keyboard still push the page in.
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            int top;
            if (Build.VERSION.SDK_INT >= 30) {
                android.graphics.Insets bars = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
                top = insets.getInsets(WindowInsets.Type.statusBars()).top;
                v.setPadding(bars.left, 0, bars.right, bars.bottom);
            } else {
                top = insets.getSystemWindowInsetTop();
                v.setPadding(insets.getSystemWindowInsetLeft(), 0,
                        insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            }
            if (top != topInset) {
                topInset = top;
                pushInset();
            }
            return insets;
        });
        web = new WebView(this);
        web.setBackgroundColor(getColor(R.color.bg));
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false); // the calibrate page plays its chirp without a tap on the player
        web.setWebViewClient(new Client());
        web.setWebChromeClient(mic);
        status = new TextView(this);
        status.setText(R.string.looking);
        status.setTextColor(getColor(R.color.fg));
        status.setTextSize(16);
        status.setGravity(Gravity.CENTER);
        status.setBackgroundColor(getColor(R.color.bg));
        status.setOnClickListener(v -> connect());
        root.addView(web, new FrameLayout.LayoutParams(-1, -1));
        root.addView(status, new FrameLayout.LayoutParams(-1, -1));
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::goBackOrFinish);
        }
    }

    /** Tell the page how tall the status bar is, in the CSS pixels its stylesheet works in. A WebView that reports
     * the inset itself gives the same number; one that does not would otherwise leave the page under the clock. */
    private void pushInset() {
        float css = topInset / getResources().getDisplayMetrics().density;
        web.evaluateJavascript(
                "document.documentElement.style.setProperty('--safe-top','" + Math.round(css * 100) / 100f + "px')", null);
    }

    // ---- the way in ---------------------------------------------------------------------------------------------

    private void connect() {
        if (looking) return;
        looking = true;
        new Thread(() -> {
            String lan = Lan.find(prefs.getString(KEY_LAN, null));
            if (lan != null) prefs.edit().putString(KEY_LAN, lan).apply();
            String[] all = Addresses.withLan(lan);
            String[] notes = new String[all.length];
            int at;
            try {
                at = Probe.first(all, notes, Probe.WAIT_MS);
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                return;
            }
            ui.post(() -> arrived(at < 0 ? null : all[at], all, notes));
        }).start();
    }

    private void arrived(String best, String[] all, String[] notes) {
        looking = false;
        if (isDestroyed()) return;
        if (best == null) {
            // A page already up keeps standing while a re-ask finds nothing; only a phone with no page keeps looking.
            if (origin == null) {
                StringBuilder why = new StringBuilder(getString(R.string.looking));
                for (int i = 0; i < notes.length; i++) why.append("\n\n").append(all[i]).append("\n").append(notes[i]);
                status.setText(why);
                status.setVisibility(View.VISIBLE);
                ui.postDelayed(this::connect, RETRY_MS);
            }
            return;
        }
        if (best.equals(origin)) return;
        origin = best;
        status.setText(getString(R.string.opening, best)); // over a slow link the page takes a while to show
        web.loadUrl(Addresses.openAt(best, prefs.getString(KEY_PAGE, null)));
    }

    private void lost() {
        origin = null;
        status.setVisibility(View.VISIBLE);
        ui.postDelayed(this::connect, RETRY_MS);
    }

    @Override
    protected void onResume() {
        super.onResume();
        connect(); // the phone may have moved between Wi-Fi and mobile data: pick the way in again
    }

    // ---- the page -----------------------------------------------------------------------------------------------

    private final class Client extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            if (origin != null && Addresses.sameOrigin(origin, url)) return false;
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (RuntimeException e) {
                // no app handles it: the page stays where it was
            }
            return true;
        }

        // Only the public name asks (HTTP Basic). The password is kept in the app's private storage; one that was
        // refused is asked for again rather than resent.
        @Override
        public void onReceivedHttpAuthRequest(WebView view, HttpAuthHandler handler, String host, String realm) {
            String user = prefs.getString(KEY_USER, null);
            String pass = prefs.getString(KEY_PASS, null);
            if (user != null && pass != null && !sentSaved) {
                sentSaved = true;
                handler.proceed(user, pass);
                return;
            }
            askPassword(handler, host, user);
        }

        @Override
        public void onPageFinished(WebView view, String url) {
            sentSaved = false;
            pushInset();
        }

        @Override
        public void onPageCommitVisible(WebView view, String url) {
            if (origin != null) status.setVisibility(View.GONE);
            pushInset();
        }

        // Also fires for the dashboard's own in-page moves (pushState), which onPageStarted does not.
        @Override
        public void doUpdateVisitedHistory(WebView view, String url, boolean isReload) {
            if (origin == null) return;
            String page = Addresses.pageOf(origin, url);
            if (page == null) prefs.edit().remove(KEY_PAGE).apply();
            else prefs.edit().putString(KEY_PAGE, page).apply();
        }

        @Override
        public void onReceivedError(WebView view, WebResourceRequest request, WebResourceError error) {
            if (request.isForMainFrame()) lost();
        }
    }

    private void askPassword(HttpAuthHandler handler, String host, String user) {
        LinearLayout form = new LinearLayout(this);
        form.setOrientation(LinearLayout.VERTICAL);
        int pad = (int) (20 * getResources().getDisplayMetrics().density);
        form.setPadding(pad, pad / 2, pad, 0);
        EditText name = new EditText(this);
        name.setHint(R.string.user);
        name.setSingleLine();
        name.setText(user == null ? "" : user);
        EditText word = new EditText(this);
        word.setHint(R.string.password);
        word.setSingleLine();
        word.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        form.addView(name);
        form.addView(word);
        new AlertDialog.Builder(this)
                .setTitle(getString(R.string.sign_in, host))
                .setView(form)
                .setPositiveButton(R.string.ok, (d, w) -> {
                    String u = name.getText().toString();
                    String p = word.getText().toString();
                    prefs.edit().putString(KEY_USER, u).putString(KEY_PASS, p).apply();
                    sentSaved = true;
                    handler.proceed(u, p);
                })
                .setNegativeButton(R.string.cancel, (d, w) -> handler.cancel())
                .setOnCancelListener(d -> handler.cancel())
                .show();
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code == Mic.REQUEST_CODE) mic.answered(results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED);
    }

    // Before API 33 the system calls this; from 33 the registered callback above handles back.
    @Override
    @SuppressWarnings("deprecation")
    @SuppressLint("GestureBackNavigation") // API 33+ goes through the registered callback instead
    public void onBackPressed() {
        goBackOrFinish();
    }

    private void goBackOrFinish() {
        if (web.canGoBack()) web.goBack();
        else finish();
    }

    @Override
    protected void onDestroy() {
        ui.removeCallbacksAndMessages(null);
        web.destroy();
        super.onDestroy();
    }
}
