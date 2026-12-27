package us.ninosh.pidashremote

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign

/** Text on a canvas, placed by its baseline and sized in pixels, as the meter's layouts are computed in pixels. */
internal fun DrawScope.label(
    measurer: TextMeasurer, text: String, x: Float, baseline: Float, px: Float, color: Color,
    align: TextAlign = TextAlign.Center, weight: FontWeight = FontWeight.Medium,
) {
    val r = measurer.measure(text, TextStyle(fontSize = px.toSp(), fontWeight = weight, fontFeatureSettings = "tnum"))
    val left = when (align) {
        TextAlign.Left, TextAlign.Start -> x
        TextAlign.Right, TextAlign.End -> x - r.size.width
        else -> x - r.size.width / 2f
    }
    drawText(r, color, Offset(left, baseline - r.firstBaseline))
}
