package us.ninosh.pidashremote;

/** Finds the Pi: the phone's own Wi-Fi first (the shortest path), then the fixed addresses all at once. */
final class Finder {
    /** `lan` is true when `origin` was found by the Wi-Fi sweep, so it is worth remembering. */
    static final class Found {
        final String origin;
        final boolean lan;
        /** Why nothing answered, one address per line; null when something did. */
        final String why;

        Found(String origin, boolean lan) {
            this(origin, lan, null);
        }

        Found(String origin, boolean lan, String why) {
            this.origin = origin;
            this.lan = lan;
            this.why = why;
        }
    }

    private Finder() {}

    /** `origin` is null when nothing answers; `why` then says what each address did. Blocks for up to a few seconds: call it from a background thread. */
    static Found find(String rememberedLan) {
        String lan = Lan.find(rememberedLan);
        if (lan != null) return new Found(lan, true);
        String[] notes = new String[Addresses.CANDIDATES.length];
        try {
            int at = Probe.first(Addresses.CANDIDATES, notes, Probe.WAIT_MS);
            return at < 0 ? new Found(null, false, report(Lan.onWifi(), notes)) : new Found(Addresses.CANDIDATES[at], false);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return new Found(null, false, "Interrupted.");
        }
    }

    /** A phone that cannot be told why it failed leaves the person guessing between Tailscale, Wi-Fi and the Pi. */
    static String report(boolean onWifi, String[] notes) {
        StringBuilder out = new StringBuilder("Cannot find the Pi.\n");
        out.append(onWifi ? "Wi-Fi: no Pi answered on this network\n" : "Wi-Fi: the phone is not on Wi-Fi\n");
        for (int i = 0; i < notes.length; i++) {
            out.append(Addresses.CANDIDATES[i].replaceFirst("^https?://", "")).append(": ").append(notes[i]).append('\n');
        }
        return out.toString().trim();
    }
}
