package us.ninosh.pidashremote

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * One of Sanzo Wada's colour combinations, as a screen uses it: the darkest colour is the deep [base] the aurora is
 * painted on, the others are the [accent] that controls take and the two lights that glow behind. Colours are only
 * ever made lighter or darker to be legible; no hue is invented.
 */
class Wada(val id: Int, val base: Color, val accent: Color, val glow2: Color, val glow3: Color, zones: List<Color>? = null) {
    val lights: List<Color> = listOf(accent, glow2, glow3)

    /** Quiet to loud, for the meter: the tab's own colours in the order that reads as a rising level. */
    val zones: List<Color> = zones ?: listOf(accent, glow3, glow2)

    /** The n-th card of a screen takes the n-th light, round again after the last, so neighbours differ and no hue is new. */
    fun light(n: Int): Color = lights[n % lights.size]

    /** The lights that carry a hue; a grey song tint would turn the whole pane dull. */
    val vivid: List<Color> = lights.filter { it.toHsv()[1] >= 0.2f }.ifEmpty { lights }

    /** A colour of this combination for a song or folder: the same name always gets the same one. */
    fun pick(key: String): Color = vivid[(key.hashCode() and 0x7fffffff) % vivid.size]

    /** The player lets the playing song tint one light, so the room changes with the track without leaving the palette. */
    fun withTrack(track: Color): Wada = Wada(id, base, accent, glow2, glow3.mixed(track, 0.5f), zones)
}

/** The combination of each tab, by number in "A Dictionary of Color Combinations". */
object Combos {
    private val peachRed = Color(0xFFF15A30)
    private val seaGreen = Color(0xFF00B49B)
    private val neutralGray = Color(0xFFB6BFC1)
    private val black = Color(0xFF111314)
    private val rosolancPurple = Color(0xFFB73F74)
    private val orangeYellow = Color(0xFFFCB315)
    private val redViolet = Color(0xFF59256A)
    private val aconiteViolet = Color(0xFFA36AA5)
    private val cinnamonBuff = Color(0xFFFDC57E)
    private val deepLyonsBlue = Color(0xFF1C4286)
    private val jasperRed = Color(0xFFEB5324)
    private val benzolGreen = Color(0xFF00978D)
    private val deepIndigo = Color(0xFF051230)
    private val blue = Color(0xFF006EB8)
    private val dullVioletBlack = Color(0xFF1E0E3F)
    private val yellow = Color(0xFFFFF200)
    private val creamYellow = Color(0xFFFDBF68)

    /** 340: Sea Green on Black, lit by Peach Red and Neutral Gray. */
    val player = Wada(340, black, seaGreen, peachRed, neutralGray)

    /** 170: Orange Yellow and Rosolanc Purple over a Red Violet taken down to a deep base. */
    val queue = Wada(170, redViolet.withValue(0.22f), orangeYellow, rosolancPurple, redViolet.withValue(0.62f), listOf(redViolet.withValue(0.62f), orangeYellow, rosolancPurple))

    /** 344: Aconite Violet on Black, with Cinnamon Buff and Deep Lyons Blue as the lights. */
    val library = Wada(344, black, aconiteViolet, cinnamonBuff, deepLyonsBlue.withValue(0.72f), listOf(deepLyonsBlue.withValue(0.72f), aconiteViolet, cinnamonBuff))

    /** 155: Jasper Red and Benzol Green over Deep Indigo, which is also lifted to be the third light. */
    val speakers = Wada(155, deepIndigo, jasperRed, benzolGreen, deepIndigo.withValue(0.6f), listOf(deepIndigo.withValue(0.6f), benzolGreen, jasperRed))

    /** 295: Blue on Dull Violet Black, with Cream Yellow and Yellow as the lights. */
    val system = Wada(295, dullVioletBlack, blue, creamYellow, yellow)

    private val all = listOf(player, queue, library, speakers, system)

    fun of(tab: Int): Wada = all[tab]

    /** The colour that says trouble: too hot, a refusal, a warning. Jasper Red of 155, the reddest of the five. */
    val hot: Color get() = jasperRed
}

/** The combination of the screen being drawn, for what needs its lights and base as well as the accent. */
val LocalWada = compositionLocalOf { Combos.player }

/** The accent of the screen being drawn; components default to it so a screen sets its colour once. */
val LocalTint = compositionLocalOf { Combos.player.accent }

object Ink {
    val base = Color(0xFF0A0C0F)
    val text = Color(0xFFF4F7F8)

    /** Secondary text: white leaning into the accent, never a grey; still above 4.5:1 on the glass over the brightest light. */
    fun soft(tint: Color): Color = text.mixed(tint, 0.15f)

    /** For what only repeats or decorates, like a unit or a hint's second line; it still clears 4.5:1 on the glass. */
    fun faint(tint: Color): Color = text.mixed(tint, 0.20f).copy(alpha = 0.94f)

    /** Whatever of the two inks is easier to read on `bg`, for labels that sit on an accent fill. */
    fun on(bg: Color): Color = if (contrastRatio(text, bg) >= contrastRatio(base, bg)) text else base
}

/** The spacing scale; every gap and padding on a screen is one of these. */
object Space {
    val xs = 4.dp
    val s = 8.dp
    val m = 12.dp
    val l = 16.dp
    val xl = 20.dp
    val xxl = 28.dp

    /** Smallest touch target. */
    val target = 48.dp
}

/** The corner radii: small for chips and fields, medium for rows, large for cards, the floating bars rounder still. */
object Radii {
    val s = 14.dp
    val m = 20.dp
    val l = 28.dp
    val bar = 32.dp
}

object Type {
    val hero = TextStyle(fontSize = 32.sp, lineHeight = 36.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.8).sp)
    val title = TextStyle(fontSize = 20.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold, letterSpacing = (-0.2).sp)
    val body = TextStyle(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Normal)
    val small = TextStyle(fontSize = 13.sp, lineHeight = 17.sp, fontWeight = FontWeight.Medium)
    val label = TextStyle(fontSize = 11.sp, lineHeight = 14.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.6.sp)
    /** Digits keep their width so a ticking clock does not shake. */
    val number = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.Medium, fontFeatureSettings = "tnum")

    /** The one big figure of a card: a clock, a percentage, a level. */
    val numeral = TextStyle(fontSize = 40.sp, lineHeight = 44.sp, fontWeight = FontWeight.Light, letterSpacing = (-1).sp, fontFeatureSettings = "tnum")
}

@Composable
fun PiTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Combos.player.accent,
            background = Ink.base,
            surface = Ink.base,
            onBackground = Ink.text,
            onSurface = Ink.text,
        ),
        content = content,
    )
}
