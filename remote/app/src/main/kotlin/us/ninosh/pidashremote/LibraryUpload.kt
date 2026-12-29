package us.ninosh.pidashremote

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.FileNotFoundException

/** Where songs go when the library is open at its top, so a phone does not scatter files among the Pi's own folders. */
internal const val UPLOAD_FOLDER = "Uploads"

internal class Picked(val uri: Uri, val name: String, val size: Long)

/** What a batch came to, in the words of the pill that shows it. */
internal fun uploadSummary(stored: Int, already: Int, failed: Int, folder: String): String {
    val parts = mutableListOf<String>()
    if (stored > 0) parts += "Added $stored ${if (stored == 1) "song" else "songs"} to $folder"
    if (already > 0) parts += "$already already there"
    if (failed > 0) parts += "$failed failed"
    return parts.joinToString(", ").ifEmpty { "Nothing uploaded" }
}

/**
 * Sends the songs a person picked, one after another, into one folder of the Pi's library. `onDone` gets the summary
 * once the last one is answered; a Pi that cannot be reached ends the batch early rather than failing every file.
 */
internal class Uploads(private val pi: Pi, private val context: Context, private val onDone: (String) -> Unit) {
    var active by mutableStateOf(false)
        private set
    var line by mutableStateOf("")
        private set
    /** 0..1 of the file being sent. */
    var fraction by mutableFloatStateOf(0f)
        private set

    private var stored = 0
    private var already = 0
    private var failed = 0

    fun start(uris: List<Uri>, folder: String) {
        if (active || uris.isEmpty()) return
        stored = 0; already = 0; failed = 0
        active = true
        send(uris.map { describe(it) }, 0, folder)
    }

    private fun send(items: List<Picked>, i: Int, folder: String) {
        if (i == items.size) return finish(folder)
        val item = items[i]
        line = "Uploading ${i + 1} of ${items.size}: ${item.name}"
        fraction = 0f
        val path = "/native/upload?name=" + Form.encode(item.name) + "&dir=" + Form.encode(folder)
        val open = PiApi.Source { context.contentResolver.openInputStream(item.uri) ?: throw FileNotFoundException() }
        val progress = PiApi.Progress { if (item.size > 0) fraction = (it.toFloat() / item.size).coerceIn(0f, 1f) }
        pi.remote.upload(path, open, item.size, progress) { reply ->
            when {
                reply.ok() -> stored++
                reply.value == Reply.ALREADY_THERE -> already++
                else -> { failed++; pi.check(reply) }
            }
            if (reply.kind == Reply.Kind.OFFLINE) finish(folder) else send(items, i + 1, folder)
        }
    }

    private fun finish(folder: String) {
        active = false
        if (stored > 0) pi.later()
        onDone(uploadSummary(stored, already, failed, folder))
    }

    private fun describe(uri: Uri): Picked {
        var name: String? = null
        var size = -1L
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
            if (it.moveToFirst()) {
                name = it.getString(0)
                if (!it.isNull(1)) size = it.getLong(1)
            }
        }
        return Picked(uri, name ?: uri.lastPathSegment.orEmpty().substringAfterLast('/'), size)
    }
}

/** Which file is going and how far along it is. */
@Composable
internal fun UploadStrip(uploads: Uploads, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    Column(modifier.fillMaxWidth().glass(tint, Radii.m).padding(Space.m), verticalArrangement = Arrangement.spacedBy(Space.s)) {
        Text(uploads.line, style = Type.small, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(50)).background(tint.copy(alpha = 0.2f))) {
            Box(Modifier.fillMaxWidth(uploads.fraction).height(6.dp).background(tint, RoundedCornerShape(50)))
        }
    }
}
