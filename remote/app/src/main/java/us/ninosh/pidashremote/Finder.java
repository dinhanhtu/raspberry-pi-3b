package us.ninosh.pidashremote;

/** Finds the Pi: the phone's own Wi-Fi first (the shortest path), then the fixed addresses all at once. */
final class Finder {
    /** `lan` is true when `origin` was found by the Wi-Fi sweep, so it is worth remembering. */
    static final class Found {
        final String origin;
        final boolean lan;

        Found(String origin, boolean lan) {
            this.origin = origin;
            this.lan = lan;
        }
    }

    private Finder() {}

    /** Null when nothing answers. Blocks for up to a few seconds: call it from a background thread. */
    static Found find(String rememberedLan) {
        String lan = Lan.find(rememberedLan);
        if (lan != null) return new Found(lan, true);
        String[] notes = new String[Addresses.CANDIDATES.length];
        try {
            int at = Probe.first(Addresses.CANDIDATES, notes, Probe.WAIT_MS);
            return at < 0 ? null : new Found(Addresses.CANDIDATES[at], false);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            return null;
        }
    }
}
