package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** A name on the left in soft tint, its value on the right in white. */
@Composable
internal fun InfoLine(name: String, value: String, modifier: Modifier = Modifier) {
    Row(modifier.fillMaxWidth().padding(vertical = 3.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text(name, style = Type.small, color = Ink.soft(LocalTint.current))
        Text(
            value.ifEmpty { "\u2013" }, style = Type.body, color = Ink.text, textAlign = TextAlign.End,
            maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(start = 12.dp),
        )
    }
}

/** The slow writes in flight (a scan runs for seconds, joining a network or pairing can take longer), by key. */
internal class Busy {
    private val keys = mutableStateListOf<String>()

    fun has(key: String): Boolean = key in keys

    /** One write per key at a time: a second tap on a scan or a join would only drop the link twice. */
    fun run(pi: Pi, key: String, path: String, vararg pairs: String, done: () -> Unit = {}) {
        if (has(key)) return
        keys.add(key)
        pi.sendSlow(path, *pairs, done = { keys.remove(key); done() })
    }
}
