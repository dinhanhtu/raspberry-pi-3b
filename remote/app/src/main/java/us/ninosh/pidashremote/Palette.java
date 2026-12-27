package us.ninosh.pidashremote;

/** The dashboard's Wada palette (assets/style.css :root), light and dark, as opaque colours: Android has no
 * translucent card over a backdrop, so each wash is mixed ahead of time. Pure, so the mixes are unit-tested. */
final class Palette {
    static final int PLAYER = 0, QUEUE = 1, LIBRARY = 2, SPEAKERS = 3, SYSTEM = 4;
    /** --tint-1..4: sea green, orange yellow, aconite violet, peach red, then a blue for System. One per tab, as the web cards have one each. */
    private static final int[] TINTS = {0xFF00B49B, 0xFFFCB315, 0xFFA36AA5, 0xFFF15A30, 0xFF3F8FD6};
    private static final int BLACK = 0xFF111314, SLATE = 0xFF34454C, GRAY = 0xFFB6BFC1, WHITE = 0xFFFFFFFF;

    final int bg, surface, text, muted, good, bad;
    private final int border;

    private Palette(boolean night) {
        bg = night ? BLACK : mix(WHITE, GRAY, 0.35f);
        surface = night ? mix(bg, SLATE, 0.42f) : mix(bg, WHITE, 0.58f);
        text = night ? mix(WHITE, GRAY, 0.38f) : BLACK;
        muted = night ? GRAY : SLATE;
        good = night ? TINTS[0] : 0xFF1A7444;
        bad = night ? TINTS[3] : 0xFFA62C37;
        border = mix(bg, muted, 0.17f);
    }

    static Palette of(boolean night) {
        return new Palette(night);
    }

    int tint(int tab) {
        return TINTS[tab];
    }

    /** The page's backdrop, corner to corner: a breath of sea green, the plain background, a breath of violet, as the web page's soft glows. */
    int[] backdrop() {
        return new int[] {mix(bg, TINTS[PLAYER], 0.12f), bg, mix(bg, TINTS[LIBRARY], 0.14f)};
    }

    /** A card: the tint washed ~16% into the surface. */
    int wash(int tab) {
        return mix(surface, TINTS[tab], 0.16f);
    }

    /** A card's outline: the tint 32% into the border colour. */
    int edge(int tab) {
        return mix(border, TINTS[tab], 0.32f);
    }

    /** A heading: the tint mixed 55% into the text colour, so it reads on the wash in both themes. */
    int heading(int tab) {
        return mix(text, TINTS[tab], 0.55f);
    }

    /** A control that is off: the card pushed 30% toward its own tint, so even "off" is coloured, never gray. */
    int off(int tab) {
        return mix(wash(tab), tint(tab), 0.30f);
    }

    /** `a` moved `t` of the way to `b`, channel by channel; alpha stays opaque. */
    static int mix(int a, int b, float t) {
        int out = 0xFF000000;
        for (int shift = 16; shift >= 0; shift -= 8) {
            int x = a >> shift & 0xff, y = b >> shift & 0xff;
            out |= Math.round(x + (y - x) * t) << shift;
        }
        return out;
    }
}
