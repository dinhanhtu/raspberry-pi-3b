package us.ninosh.pidashremote

import android.content.Intent
import android.content.pm.ApplicationInfo
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier

/** The single activity: finding the Pi, the password screen for the public name, or the app itself. */
class MainActivity : ComponentActivity() {
    private sealed interface Screen {
        data class Message(val text: String, val button: String?) : Screen
        data class Login(val origin: String, val notice: String) : Screen
        data class Running(val pi: Pi) : Screen
    }

    private lateinit var prefs: Prefs
    private var screen by mutableStateOf<Screen>(Screen.Message("Looking for the Pi\u2026", null))
    private var attempt = 0

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        prefs = Prefs(this)
        setContent {
            PiTheme {
                Box(Modifier.fillMaxSize()) {
                    when (val s = screen) {
                        is Screen.Running -> App(s.pi, ::retry)
                        else -> {
                            Aurora(Combos.player, { 0f })
                            when (s) {
                                is Screen.Message -> Gate(s.text, s.button, ::connect)
                                is Screen.Login -> Login(s.notice) { user, password -> prefs.saveLogin(user, password); run(s.origin) }
                                is Screen.Running -> Unit
                            }
                        }
                    }
                }
            }
        }
        connect()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        // The notification of a running upload brings the app back through here; looking for the Pi again would drop the upload.
        if ((screen as? Screen.Running) != null && override() == null) return
        connect()
    }

    /** A debuggable build may be pointed at a server with `--es origin http://...`, for testing without a Pi. */
    private fun override(): String? =
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) intent.getStringExtra("origin") else null

    private fun drop() {
        (screen as? Screen.Running)?.pi?.remote?.close()
    }

    /** Looks for the Pi off the main thread; a newer attempt makes an older one's answer moot. */
    private fun connect() {
        val mine = ++attempt
        drop()
        screen = Screen.Message("Looking for the Pi\u2026", null)
        val forced = override()
        val lan = prefs.lan()
        Thread({
            val found = if (forced != null) Finder.Found(forced, false) else Finder.find(lan)
            runOnUiThread { if (mine == attempt && !isDestroyed) found(found) }
        }, "pidash-find").start()
    }

    private fun found(f: Finder.Found) {
        val origin = f.origin
        when {
            origin == null -> screen = Screen.Message(f.why, "Retry")
            Addresses.needsPassword(origin) && !prefs.hasLogin() ->
                screen = Screen.Login(origin, "The Pi is reachable only through its public name, which asks for a password.")
            else -> {
                if (f.lan) prefs.saveLan(origin)
                run(origin)
            }
        }
    }

    private fun run(origin: String) {
        drop()
        val auth = if (prefs.hasLogin()) Auth.basic(prefs.user(), prefs.password()) else null
        val remote = Remote(PiApi(origin, auth)) {
            prefs.clearLogin()
            screen = Screen.Login(origin, "The Pi did not accept that user or password.")
        }
        screen = Screen.Running(Pi(remote, this))
    }

    /** Offline means the address may have changed, so look for the Pi again; anything else just reads again. */
    private fun retry() {
        val pi = (screen as? Screen.Running)?.pi
        if (pi?.problem?.kind == Reply.Kind.OFFLINE) connect() else pi?.dismiss()
    }
}
