package us.ninosh.pidashremote

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** Four rising bars, lit up to the link quality; the unlit ones stay visible so the scale reads. */
@Composable
internal fun SignalBars(quality: Int, modifier: Modifier = Modifier, tint: Color = LocalTint.current) {
    val lit = signalBars(quality)
    Canvas(modifier.size(width = 28.dp, height = 22.dp)) {
        val gap = 3.dp.toPx()
        val w = (size.width - gap * 3) / 4
        for (i in 0 until 4) {
            val h = size.height * (i + 1) / 4
            drawRoundRect(if (i < lit) tint else tint.copy(alpha = 0.22f), Offset(i * (w + gap), size.height - h), Size(w, h), CornerRadius(2.dp.toPx()))
        }
    }
}
