package us.ninosh.pidashremote

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/** The dashboard's Wada tints, one per tab, as the web cards have one each. */
object Tint {
    val player = Color(0xFF00B49B)
    val queue = Color(0xFFFCB315)
    val library = Color(0xFFA36AA5)
    val speakers = Color(0xFFF15A30)
    val system = Color(0xFF3F8FD6)
    private val all = listOf(player, queue, library, speakers, system)

    fun of(tab: Int): Color = all[tab]
}

/** The accent of the screen being drawn; components default to it so a screen sets its colour once. */
val LocalTint = compositionLocalOf { Tint.player }

object Ink {
    val base = Color(0xFF0A0C0F)
    val text = Color(0xFFF4F7F8)

    /** Secondary text: white leaning into the accent, never a grey. */
    fun soft(tint: Color): Color = text.mixed(tint, 0.30f).copy(alpha = 0.78f)
    fun faint(tint: Color): Color = text.mixed(tint, 0.45f).copy(alpha = 0.52f)
}

object Type {
    val hero = TextStyle(fontSize = 30.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.6).sp)
    val title = TextStyle(fontSize = 20.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.2).sp)
    val body = TextStyle(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Normal)
    val small = TextStyle(fontSize = 13.sp, lineHeight = 17.sp, fontWeight = FontWeight.Medium)
    val label = TextStyle(fontSize = 11.sp, lineHeight = 14.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.4.sp)
    /** Digits keep their width so a ticking clock does not shake. */
    val number = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium, fontFeatureSettings = "tnum")
}

@Composable
fun PiTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Tint.player,
            background = Ink.base,
            surface = Ink.base,
            onBackground = Ink.text,
            onSurface = Ink.text,
        ),
        content = content,
    )
}
