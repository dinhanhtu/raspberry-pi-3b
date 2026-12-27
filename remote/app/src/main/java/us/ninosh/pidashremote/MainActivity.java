package us.ninosh.pidashremote;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.res.Configuration;
import android.os.Bundle;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;

/** The single activity: finding the Pi, the password screen for the public name, or the five tabs. */
public final class MainActivity extends Activity implements Host {
    private static final String[] TITLES = {"Player", "Queue", "Library", "Speakers", "System"};

    private Prefs prefs;
    private FrameLayout root;
    private FrameLayout content;
    private Remote remote;
    private Tab[] tabs;
    private TabBar bar;
    private Banner banner;
    private int current;
    private boolean resumed;
    private boolean offline;
    private int attempt;
    /** Draws the screen now showing again, for a change of day/night mode. */
    private Runnable redraw;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        prefs = new Prefs(this);
        root = new FrameLayout(this);
        content = new FrameLayout(this);
        root.addView(content);
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            Ui.pad(v, insets);
            return insets;
        });
        setContentView(root);
        root.setBackground(Ui.backdrop(this));
        connect();
    }

    @Override
    public void onConfigurationChanged(Configuration config) {
        super.onConfigurationChanged(config);
        root.setBackground(Ui.backdrop(this));
        if (redraw != null) redraw.run();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        connect();
    }

    /** A debuggable build may be pointed at a server with `--es origin http://...`, for testing without a Pi. */
    private String override() {
        boolean debuggable = (getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0;
        return debuggable ? getIntent().getStringExtra("origin") : null;
    }

    /** Drops the screen and the connection now showing. */
    private void reset() {
        if (tabs != null) tabs[current].hide();
        if (remote != null) remote.close();
        tabs = null;
        remote = null;
        content.removeAllViews();
    }

    private void show(View v) {
        reset();
        content.addView(v);
    }

    private void showNotice(String message, String button) {
        redraw = () -> showNotice(message, button);
        show(Notice.view(this, message, button, this::connect));
    }

    /** Looks for the Pi off the main thread; a newer attempt makes an older one's answer moot. */
    private void connect() {
        int mine = ++attempt;
        showNotice("Looking for the Pi\u2026", null);
        String forced = override();
        String lan = prefs.lan();
        new Thread(() -> {
            Finder.Found f = forced != null ? new Finder.Found(forced, false) : Finder.find(lan);
            runOnUiThread(() -> {
                if (mine == attempt && !isDestroyed()) found(f);
            });
        }, "pidash-find").start();
    }

    private void found(Finder.Found f) {
        if (f.origin == null) {
            showNotice(f.why, "Retry");
        } else if (Addresses.needsPassword(f.origin) && !prefs.hasLogin()) {
            showLogin(f.origin, "The Pi is reachable only through its public name, which asks for a password.");
        } else {
            if (f.lan) prefs.saveLan(f.origin);
            showApp(f.origin, 0);
        }
    }

    private void showLogin(String origin, String notice) {
        redraw = () -> showLogin(origin, notice);
        show(LoginScreen.view(this, notice, (user, password) -> {
            prefs.saveLogin(user, password);
            showApp(origin, 0);
        }));
    }

    private void showApp(String origin, int tab) {
        redraw = () -> showApp(origin, current);
        reset();
        String auth = prefs.hasLogin() ? Auth.basic(prefs.user(), prefs.password()) : null;
        remote = new Remote(new PiApi(origin, auth), () -> {
            prefs.clearLogin();
            showLogin(origin, "The Pi did not accept that user or password.");
        });
        tabs = new Tab[] {new PlayerTab(this), new QueueTab(this), new LibraryTab(this), new SpeakersTab(this), new SystemTab(this)};
        LinearLayout column = new LinearLayout(this);
        column.setOrientation(LinearLayout.VERTICAL);
        banner = new Banner(this, this::retry);
        column.addView(banner);
        FrameLayout pages = new FrameLayout(this);
        for (Tab t : tabs) {
            t.view().setVisibility(View.GONE);
            pages.addView(t.view());
        }
        column.addView(pages, new LinearLayout.LayoutParams(-1, 0, 1));
        column.addView(new MeterView(this, remote, false));
        bar = new TabBar(this, TITLES, this::select);
        column.addView(bar);
        content.addView(column);
        current = tab;
        tabs[tab].view().setVisibility(View.VISIBLE);
        bar.select(tab);
        if (resumed) tabs[tab].show();
    }

    /** Offline means the address may have changed, so look for the Pi again; anything else just reads again. */
    private void retry() {
        if (offline) connect();
        else tabs[current].refresh();
    }

    private void select(int index) {
        tabs[current].hide();
        tabs[current].view().setVisibility(View.GONE);
        current = index;
        tabs[index].view().setVisibility(View.VISIBLE);
        bar.select(index);
        if (resumed) tabs[index].show();
    }

    @Override
    protected void onResume() {
        super.onResume();
        resumed = true;
        if (tabs != null) tabs[current].show();
    }

    @Override
    protected void onPause() {
        resumed = false;
        if (tabs != null) tabs[current].hide();
        super.onPause();
    }

    @Override
    public Context context() {
        return this;
    }

    @Override
    public Remote remote() {
        return remote;
    }

    @Override
    public boolean check(Reply reply) {
        offline = reply.kind == Reply.Kind.OFFLINE;
        if (!reply.ok()) {
            banner.show(reply);
            return false;
        }
        banner.clear(false);
        return true;
    }
}
