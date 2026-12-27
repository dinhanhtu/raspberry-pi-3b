package us.ninosh.pidashremote;

import java.util.Locale;

/** Words and numbers as the screens show them. */
final class Fmt {
    private Fmt() {}

    /** 83 -> "1:23", 3723 -> "1:02:03". */
    static String clock(double seconds) {
        long s = Math.max(0, Math.round(seconds));
        return s >= 3600
                ? String.format(Locale.ROOT, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
                : String.format(Locale.ROOT, "%d:%02d", s / 60, s % 60);
    }

    /** The last path part without its extension: what the player shows for a file that has no title tag. */
    static String stem(String path) {
        String name = path.substring(path.lastIndexOf('/') + 1);
        int dot = name.lastIndexOf('.');
        return dot > 0 ? name.substring(0, dot) : name;
    }

    /** "Artist \u00b7 3:20" with whichever of the two there is. */
    static String sub(String artist, int seconds) {
        String time = seconds > 0 ? clock(seconds) : "";
        return artist.isEmpty() ? time : time.isEmpty() ? artist : artist + " \u00b7 " + time;
    }

    static String firstNonEmpty(String a, String b) {
        return a.isEmpty() ? b : a;
    }
}
