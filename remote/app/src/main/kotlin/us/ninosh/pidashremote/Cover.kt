package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The cover of the track on, fetched once per track; null while loading and when the Pi has none (it sends a placeholder SVG then). */
@Composable
internal fun rememberCover(pi: Pi, file: String): ImageBitmap? {
    var bitmap by remember(file) { mutableStateOf<ImageBitmap?>(null) }
    LaunchedEffect(file) {
        if (file.isEmpty()) return@LaunchedEffect
        pi.remote.image("/art") { reply ->
            val data = reply.value as? ByteArray
            if (reply.ok() && data != null) us.ninosh.pidashremote.Cover.decode(data, 900)?.let { bitmap = it.asImageBitmap() }
        }
    }
    return bitmap
}

/**
 * The cover, or when there is none a diagonal wash from two lights of the tab's combination with concentric rings and a
 * note, so it is never a grey block.
 */
@Composable
fun CoverArt(art: ImageBitmap?, from: Color, to: Color, radius: Dp, modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(radius)
    if (art != null) {
        Image(art, null, modifier.clip(shape), contentScale = ContentScale.Crop)
        return
    }
    Box(modifier.clip(shape).background(Brush.linearGradient(listOf(from, to.mixed(Ink.base, 0.35f)))), Alignment.Center) {
        Canvas(Modifier.fillMaxSize()) {
            val c = Offset(size.width * 0.5f, size.height * 0.5f)
            val line = Stroke(1.5.dp.toPx())
            for (i in 1..5) drawCircle(Color.White.copy(alpha = 0.10f - i * 0.012f), size.minDimension * i * 0.11f, c, style = line)
        }
        GlyphIcon(Glyph.Note, Color.White.copy(alpha = 0.9f), size = (radius.value * 2.4f).coerceAtLeast(20f).dp)
    }
}
