package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import org.json.JSONArray

/** What the person is being asked; one at a time. */
private sealed interface QueueAsk {
    data object Clear : QueueAsk
    data object Save : QueueAsk
    data class Forget(val name: String) : QueueAsk
}

/** The queue: tap a song to play it, remove one, clear, and keep named copies. */
@Composable
internal fun QueueScreen(pi: Pi) {
    val queue by pi.poll("/native/queue", 2500, QueueView::parse)
    val saved by pi.poll("/native/saved", 2500) { Json.strings(it as JSONArray) }
    var ask by remember { mutableStateOf<QueueAsk?>(null) }
    // A removed row goes at once; the Pi's list takes over when its length moves, so a poll in between cannot bring it back.
    val gone = remember(queue?.length) { mutableStateListOf<Int>() }
    val shown = queue?.rows.orEmpty().filter { it.pos !in gone }

    LazyColumn(Modifier.fillMaxSize(), contentPadding = screenPadding(), verticalArrangement = Arrangement.spacedBy(Space.s)) {
        item { ScreenTitle("Queue") }
        if (queue == null) item { Skeleton("Reading the queue\u2026", bars = 4) }
        queue?.let { q ->
            if (q.length == 0) item { GlyphEmptyState(Glyph.Queue, "The queue is empty", "Add songs from the Library.") }
            else item { QueueHeader(q.header(), { ask = QueueAsk.Clear }, { ask = QueueAsk.Save }, Modifier.padding(bottom = Space.xs)) }
            items(shown, key = { it.pos }) { row ->
                QueueRow(
                    row, row.pos == q.current,
                    { pi.send("/act/player/play", "pos", row.pos.toString()) },
                    { gone += row.pos; pi.send("/act/queue/remove", "pos", row.pos.toString(), failed = { gone -= row.pos }) },
                )
            }
        }
        item { SectionLabel("Saved queues", Modifier.padding(top = Space.l)) }
        val names = saved.orEmpty()
        if (saved != null && names.isEmpty()) item { Text("None saved yet.", style = Type.body, color = Ink.soft(LocalTint.current), modifier = Modifier.padding(start = Space.xs)) }
        items(names, key = { "saved:$it" }) { name ->
            SavedRow(name, { pi.send("/act/queue/restore", "name", name) }, { ask = QueueAsk.Forget(name) })
        }
    }

    when (val a = ask) {
        QueueAsk.Clear -> QueueConfirm("Clear the whole queue?", "Clear", { pi.send("/act/queue/clear") }, { ask = null })
        QueueAsk.Save -> QueueNameDialog({ pi.send("/act/queue/save", "name", it) }, { ask = null })
        is QueueAsk.Forget -> QueueConfirm("Forget the saved queue \"${a.name}\"?", "Forget", { pi.send("/act/queue/forget", "name", a.name) }, { ask = null })
        null -> Unit
    }
}

/** The count and length of the queue, and the two things done to the whole of it. */
@Composable
private fun QueueHeader(header: Pair<String, String>, onClear: () -> Unit, onSave: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    GlassCard(modifier) {
        Text(header.first, style = Type.hero, color = Ink.text)
        Text(header.second, style = Type.body, color = Ink.soft(tint), modifier = Modifier.padding(top = 2.dp))
        Row(Modifier.fillMaxWidth().padding(top = Space.m), Arrangement.spacedBy(Space.s), Alignment.CenterVertically) {
            Chip("Save as\u2026", true, onSave)
            Chip("Clear", false, onClear)
        }
    }
}
