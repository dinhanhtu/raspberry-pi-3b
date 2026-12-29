package us.ninosh.pidashremote

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.FileNotFoundException
import kotlinx.coroutines.delay

/** Where songs go when the library is open at its top, so a phone does not scatter files among the Pi's own folders. */
internal const val UPLOAD_FOLDER = "Uploads"

/** One song to send; `dir` is the folder under the upload's target that it belongs in. */
internal class Picked(val uri: Uri, val name: String, val size: Long, val dir: String = "")

/** What a batch came to, in the words of the pill that shows it. */
internal fun uploadSummary(stored: Int, already: Int, failed: Int, folder: String, cancelled: Boolean = false): String {
    val parts = mutableListOf<String>()
    if (stored > 0) parts += "Added $stored ${if (stored == 1) "song" else "songs"} to $folder"
    if (already > 0) parts += "$already already there"
    if (failed > 0) parts += "$failed failed"
    if (cancelled) parts += if (parts.isEmpty()) "Cancelled" else "cancelled"
    return parts.joinToString(", ").ifEmpty { "Nothing uploaded" }
}

/**
 * Sends the songs a person picked, one after another, into one folder of the Pi's library. It belongs to the app, not
 * to the Library screen, so the progress stays in view while the person looks elsewhere. A Pi that cannot be reached
 * ends the batch early rather than failing every file.
 */
internal class Uploads(private val pi: Pi, private val context: Context) {
    var active by mutableStateOf(false)
        private set
    /** Shows the strip: while sending, and for a few seconds after with what the batch came to. */
    var visible by mutableStateOf(false)
        private set
    /** The file being sent, then the summary. */
    var line by mutableStateOf("")
        private set
    /** 0..1 of the file being sent. */
    var fraction by mutableFloatStateOf(0f)
        private set

    private var stored = 0
    private var already = 0
    private var failed = 0
    @Volatile private var cancelled = false
    private var reading = false
    /** Tells a folder read that finishes late whether its batch is still the one wanted. */
    private var run = 0

    /** Stops the batch: the file in flight is dropped (the Pi discards the part) and the rest are not started. */
    fun cancel() {
        cancelled = true
        if (reading) { reading = false; run++; active = false; line = uploadSummary(0, 0, 0, "", true) }
    }

    fun start(uris: List<Uri>, folder: String) {
        if (uris.isEmpty() || !begin("")) return
        send(uris.map { describe(it) }, 0, folder)
    }

    /** A whole folder: it goes in as a folder of the same name under `folder`, its sub-folders kept. */
    fun startFolder(tree: Uri, folder: String) {
        if (!begin("Reading the folder")) return
        reading = true
        val mine = run
        Thread {
            val found = try { walk(context, tree) } catch (e: RuntimeException) { null }
            Handler(Looper.getMainLooper()).post {
                if (run != mine) return@post
                reading = false
                val target = joinFolder(folder, found?.name.orEmpty())
                if (found == null || found.items.isEmpty()) {
                    active = false
                    line = if (found == null) "The phone could not read that folder" else "No music files in ${found.name}"
                } else send(found.items, 0, target)
            }
        }.start()
    }

    private fun begin(reading: String): Boolean {
        if (active) return false
        stored = 0; already = 0; failed = 0
        cancelled = false
        run++
        active = true
        visible = true
        fraction = 0f
        line = reading
        return true
    }

    private fun send(items: List<Picked>, i: Int, folder: String) {
        if (i == items.size) return finish(folder)
        val item = items[i]
        line = "Uploading ${i + 1} of ${items.size}: ${item.name}"
        fraction = 0f
        val path = "/native/upload?name=" + Form.encode(item.name) + "&dir=" + Form.encode(joinFolder(folder, item.dir))
        val open = PiApi.Source { context.contentResolver.openInputStream(item.uri) ?: throw FileNotFoundException() }
        val progress = PiApi.Progress { if (item.size > 0) fraction = (it.toFloat() / item.size).coerceIn(0f, 1f) }
        pi.remote.upload(path, open, item.size, progress, { cancelled }) { reply ->
            if (cancelled && !reply.ok()) return@upload finish(folder)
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
        line = uploadSummary(stored, already, failed, folder, cancelled)
        if (stored > 0) pi.later()
    }

    fun clear() { visible = false }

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

/** Which file is going and how far along it is; then what the batch came to, for a few seconds. */
@Composable
internal fun UploadStrip(uploads: Uploads, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    LaunchedEffect(uploads.visible, uploads.active) { if (uploads.visible && !uploads.active) { delay(SUMMARY_MS); uploads.clear() } }
    AnimatedVisibility(uploads.visible, modifier, enter = fadeIn() + expandVertically(), exit = fadeOut() + shrinkVertically()) {
        Column(Modifier.padding(bottom = Space.s)) {
            Column(Modifier.fillMaxWidth().glass(tint, Radii.m).padding(Space.m), verticalArrangement = Arrangement.spacedBy(Space.s)) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(uploads.line, Modifier.weight(1f), style = Type.small, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    if (uploads.active) RoundButton(Glyph.Close, "Cancel the upload", uploads::cancel, circle = 28.dp)
                }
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
