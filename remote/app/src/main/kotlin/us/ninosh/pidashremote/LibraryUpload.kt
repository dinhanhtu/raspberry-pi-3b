package us.ninosh.pidashremote

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.FileNotFoundException

/**
 * Sends the songs a person picked, one after another, into one folder of the Pi's library. It belongs to the app, not
 * to the Library screen, so the progress stays in view while the person looks elsewhere. A file the Pi could not be
 * reached for is sent again from its start (the Pi dropped the part); once the tries run out the batch ends early.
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
    /** Speed and time left, under the file name while sending. */
    var detail by mutableStateOf("")
        private set
    /** 0..1 of the batch when every size is known, else of the file being sent. */
    var fraction by mutableFloatStateOf(0f)
        private set

    private var stored = 0
    private val there = mutableListOf<String>()
    private val failures = mutableListOf<Pair<String, String>>()
    /** Which songs were skipped or failed, kept after the batch until the person closes the strip. */
    var report by mutableStateOf(UploadReport())
        private set
    private var total = -1L
    private var doneBytes = 0L
    private var rate = Rate()
    @Volatile private var cancelled = false
    private var reading = false
    /** Tells a folder read that finishes late whether its batch is still the one wanted. */
    private var run = 0
    private val main = Handler(Looper.getMainLooper())
    private var waiting: Runnable? = null
    private var abandon: () -> Unit = {}

    /** Stops the batch: the file in flight is dropped (the Pi discards the part) and the rest are not started. */
    fun cancel() {
        cancelled = true
        waiting?.let { main.removeCallbacks(it); waiting = null; abandon() }
        if (reading) { reading = false; run++; settle(uploadSummary(0, 0, 0, "", true)) }
    }

    fun start(uris: List<Uri>, folder: String) {
        if (uris.isEmpty() || !begin("")) return
        val items = uris.map { describe(it) }
        plan(items)
        send(items, 0, folder)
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
                    settle(if (found == null) "The phone could not read that folder" else "No music files in ${found.name}")
                } else { plan(found.items); send(found.items, 0, target) }
            }
        }.start()
    }

    /** The batch's size, when the phone knows every file's, so the bar and the time left cover all of it. */
    private fun plan(items: List<Picked>) {
        total = if (items.all { it.size >= 0 }) items.sumOf { it.size } else -1L
        doneBytes = 0
        rate = Rate()
    }

    private fun begin(reading: String): Boolean {
        if (active) return false
        stored = 0; there.clear(); failures.clear(); report = UploadReport()
        cancelled = false
        run++
        active = true
        visible = true
        askToRunInBackground(context)
        UploadService.start(context) { Handler(Looper.getMainLooper()).post { cancel() } }
        fraction = 0f
        line = reading
        return true
    }

    /** Asks the Pi first: a song it has is skipped without sending a byte, where a refusal after the fact would come only once all of it was sent. */
    private fun send(items: List<Picked>, i: Int, folder: String, attempt: Int = 0) {
        if (i == items.size) return finish(folder)
        val item = items[i]
        line = "Uploading ${i + 1} of ${items.size}: ${item.name}"
        fraction = if (total > 0) doneBytes.toFloat() / total else 0f
        val path = "/native/upload?name=" + Form.encode(item.name) + "&dir=" + Form.encode(joinFolder(folder, item.dir))
        pi.remote.has(path) { have ->
            when {
                cancelled -> finish(folder)
                have.ok() -> { there += reportName(item); if (item.size > 0) doneBytes += item.size; send(items, i + 1, folder) }
                else -> transmit(items, i, folder, attempt, path)
            }
        }
    }

    private fun transmit(items: List<Picked>, i: Int, folder: String, attempt: Int, path: String) {
        val item = items[i]
        val open = PiApi.Source { context.contentResolver.openInputStream(item.uri) ?: throw FileNotFoundException() }
        val progress = PiApi.Progress { progressed(item, it) }
        pi.remote.upload(path, open, item.size, progress, { cancelled }) { reply ->
            if (cancelled && !reply.ok()) return@upload finish(folder)
            if (reply.kind == Reply.Kind.OFFLINE) retryWaitMs(attempt)?.let { return@upload retry(items, i, folder, attempt, it) }
            if (item.size > 0) doneBytes += item.size
            when {
                reply.ok() -> stored++
                reply.value == Reply.ALREADY_THERE -> there += reportName(item)
                else -> { failures += reportName(item) to (reply.error ?: "Failed"); pi.check(reply) }
            }
            if (reply.kind == Reply.Kind.OFFLINE) { failures += items.drop(i + 1).map { reportName(it) to "Not sent" }; finish(folder) } else send(items, i + 1, folder)
        }
    }

    private fun retry(items: List<Picked>, i: Int, folder: String, attempt: Int, waitMs: Long) {
        line = retryLine(attempt, items[i].name)
        detail = ""
        rate = Rate()
        fraction = if (total > 0) doneBytes.toFloat() / total else 0f
        UploadService.update(context, line, detail, fraction)
        val next = Runnable { waiting = null; send(items, i, folder, attempt + 1) }
        waiting = next
        abandon = { finish(folder) }
        main.postDelayed(next, waitMs)
    }

    private fun progressed(item: Picked, sent: Long) {
        val soFar = doneBytes + sent
        rate.add(SystemClock.uptimeMillis(), soFar)
        if (total > 0) {
            fraction = (soFar.toFloat() / total).coerceIn(0f, 1f)
            detail = uploadDetail(rate.perSecond(), (total - soFar).coerceAtLeast(0))
        } else {
            if (item.size > 0) fraction = (sent.toFloat() / item.size).coerceIn(0f, 1f)
            detail = uploadDetail(rate.perSecond(), -1)
        }
        UploadService.update(context, line, detail, fraction)
    }

    private fun finish(folder: String) {
        settle(uploadSummary(stored, there.size, failures.size, folder, cancelled))
        if (stored > 0) pi.later()
    }

    /** The batch is over, one way or another: the strip and the notification both say how. */
    private fun settle(summary: String) {
        active = false
        detail = ""
        line = summary
        report = UploadReport(there.toList(), failures.toList())
        UploadService.stop(context, summary)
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
