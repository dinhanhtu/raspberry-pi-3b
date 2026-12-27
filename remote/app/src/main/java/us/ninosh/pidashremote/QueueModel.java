package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/** GET /native/queue: a window of the queue around the song on (never the whole of a long queue). */
final class QueueModel {
    static final class Entry {
        final int pos;
        final String title;
        final String artist;
        final int seconds;

        private Entry(JSONObject o) {
            pos = Json.num(o, "pos", 0);
            title = Fmt.firstNonEmpty(Json.str(o, "title"), Fmt.stem(Json.str(o, "file")));
            artist = Json.str(o, "artist");
            seconds = Json.num(o, "time", 0);
        }

        String sub() {
            return Fmt.sub(artist, seconds);
        }
    }

    final List<Entry> entries = new ArrayList<>();
    /** The song on, or -1 when nothing is. */
    final int current;
    final int length;

    QueueModel(JSONObject v) {
        for (JSONObject o : Json.objects(v, "entries")) entries.add(new Entry(o));
        current = Json.num(v, "pos", -1);
        length = Json.num(v, "length", 0);
    }

    /** Equal when it would draw the same rows, so a poll that changed nothing does not rebuild the list. */
    String signature() {
        StringBuilder s = new StringBuilder().append(current).append('/').append(length);
        for (Entry e : entries) s.append('|').append(e.pos).append(e.title).append(e.artist);
        return s.toString();
    }
}
