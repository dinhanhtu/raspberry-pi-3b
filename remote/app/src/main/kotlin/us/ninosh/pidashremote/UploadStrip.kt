package us.ninosh.pidashremote

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** Which file is going and how far along it is; then what the batch came to, for a few seconds. */
@Composable
internal fun UploadStrip(uploads: Uploads, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    var details by remember { mutableStateOf(false) }
    // A summary that names songs stays until it is read and closed; one that does not goes by itself.
    LaunchedEffect(uploads.visible, uploads.active) { if (uploads.visible && !uploads.active && uploads.report.empty) { delay(SUMMARY_MS); uploads.clear() } }
    if (details) UploadReportDialog(uploads.report) { details = false }
    AnimatedVisibility(uploads.visible, modifier, enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
        Column(Modifier.padding(bottom = Space.s)) {
            Column(Modifier.fillMaxWidth().glass(tint, Radii.m).padding(Space.m), verticalArrangement = Arrangement.spacedBy(Space.s)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(uploads.line, Modifier.weight(1f), style = Type.small, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (uploads.active) RoundButton(Glyph.Close, "Cancel the upload", uploads::cancel, circle = 28.dp)
                    else if (!uploads.report.empty) {
                        Chip("Details", true, { details = true })
                        RoundButton(Glyph.Close, "Dismiss", uploads::clear, circle = 28.dp)
                    }
                }
                if (uploads.active && uploads.detail.isNotEmpty()) Text(uploads.detail, style = Type.small, color = Ink.soft(tint), maxLines = 1)
                if (uploads.active) {
                    Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(50)).background(tint.copy(alpha = 0.2f))) {
                        Box(Modifier.fillMaxWidth(uploads.fraction).height(6.dp).background(tint, RoundedCornerShape(50)))
                    }
                }
            }
        }
    }
}

private const val SUMMARY_MS = 5000L
