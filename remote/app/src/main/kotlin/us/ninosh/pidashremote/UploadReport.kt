package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

/** The songs of a batch that did not go: the ones the Pi already had, and the ones that failed with a reason. */
internal class UploadReport(val there: List<String> = emptyList(), val failed: List<Pair<String, String>> = emptyList()) {
    val empty get() = there.isEmpty() && failed.isEmpty()
}

/** How a song is named in the report: its folder in a folder upload tells apart two songs of one name. */
internal fun reportName(item: Picked) = reportName(item.dir, item.name)

internal fun reportName(dir: String, name: String) = joinFolder(dir, name)

@Composable
internal fun UploadReportDialog(report: UploadReport, onClose: () -> Unit) {
    val tint = LocalTint.current
    DialogPane(onClose, tint) {
        Column(Modifier.heightIn(max = 380.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(Space.s)) {
            if (report.failed.isNotEmpty()) {
                Text("Failed (${report.failed.size})", style = Type.title, color = Ink.text)
                report.failed.forEach { (name, why) ->
                    Text(name, style = Type.body, color = Ink.text)
                    Text(why, style = Type.small, color = Ink.soft(tint))
                }
            }
            if (report.there.isNotEmpty()) {
                Text("Already on the Pi (${report.there.size})", style = Type.title, color = Ink.text)
                report.there.forEach { Text(it, style = Type.body, color = Ink.text) }
            }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.End) { Chip("Close", true, onClose, tint = tint) }
    }
}
