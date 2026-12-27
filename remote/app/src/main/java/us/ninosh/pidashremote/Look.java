package us.ninosh.pidashremote;

/** The meter's three looks, as the web page has them, and the spectrum, which only the app has. The chosen one is kept in {@link Prefs}. */
enum Look {
    BARS("Bars", "bars"), NEEDLE("Needle", "needle"), TALL("Tall", "tall"), SPECTRUM("Spectrum", "spectrum");

    final String label;
    final String key;

    Look(String label, String key) {
        this.label = label;
        this.key = key;
    }

    /** The look a tap on the button moves to. */
    Look next() {
        return values()[(ordinal() + 1) % values().length];
    }

    /** An unknown or missing key is the first look, so a value from an older version never breaks the screen. */
    static Look of(String key) {
        for (Look l : values()) if (l.key.equals(key)) return l;
        return BARS;
    }
}
