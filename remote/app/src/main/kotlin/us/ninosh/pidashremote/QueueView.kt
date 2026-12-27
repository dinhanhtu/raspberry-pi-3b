package us.ninosh.pidashremote

import org.json.JSONObject

/** One queue row as drawn; plain data so an unchanged poll compares equal and draws nothing again. */
internal data class QueueRowData(val pos: Int, val file: String, val title: String, val sub: String, val seconds: Int) {
    /** The glow of the song, the same one the player gives it; the title stands in when the Pi sent no file. */
    val color get() = trackColor(file.ifEmpty { title })
}

/** GET /native/queue: a window of the queue around the song on, never the whole of a long one. */
internal data class QueueView(val rows: List<QueueRowData>, val current: Int, val length: Int) {
    /** "12 tracks" and what the rows shown add up to; says which window when the queue is longer than it. */
    fun header(): Pair<String, String> {
        val count = if (length == 1) "1 track" else "$length tracks"
        val time = runtime(rows.sumOf { it.seconds })
        if (rows.isEmpty() || rows.size >= length) return count to time
        return count to "Tracks ${rows.first().pos + 1}\u2013${rows.last().pos + 1} \u00b7 $time"
    }

    companion object {
        fun parse(v: Any): QueueView {
            val json = v as JSONObject
            val model = QueueModel(json)
            // The model keeps no file name, and the colour of a song is made from it.
            val files = Json.objects(json, "entries").map { Json.str(it, "file") }
            val rows = model.entries.mapIndexed { i, e -> QueueRowData(e.pos, files[i], e.title, e.sub(), e.seconds) }
            return QueueView(rows, model.current, model.length)
        }
    }
}

/** 45 -> "45 s", 720 -> "12 min", 4320 -> "1 h 12 min": a total for a header, not a clock. */
internal fun runtime(seconds: Int): String {
    val minutes = (seconds + 30) / 60
    return when {
        seconds < 60 -> "$seconds s"
        minutes < 60 -> "$minutes min"
        else -> if (minutes % 60 == 0) "${minutes / 60} h" else "${minutes / 60} h ${minutes % 60} min"
    }
}
