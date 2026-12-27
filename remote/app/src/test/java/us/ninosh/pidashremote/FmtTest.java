package us.ninosh.pidashremote;

import static org.junit.Assert.assertEquals;

import org.junit.Test;

public class FmtTest {
    @Test
    public void clockShowsMinutesAndHours() {
        assertEquals("0:00", Fmt.clock(-3));
        assertEquals("1:23", Fmt.clock(83.4));
        assertEquals("1:02:03", Fmt.clock(3723));
    }

    @Test
    public void stemIsTheFileNameWithoutFolderOrExtension() {
        assertEquals("Neon Sky", Fmt.stem("Rock/Neon Sky.mp3"));
        assertEquals("Loose", Fmt.stem("Loose.mp3"));
        assertEquals(".hidden", Fmt.stem("a/.hidden"));
    }

    @Test
    public void subJoinsWhatThereIs() {
        assertEquals("The Lamps \u00b7 4:00", Fmt.sub("The Lamps", 240));
        assertEquals("The Lamps", Fmt.sub("The Lamps", 0));
        assertEquals("4:00", Fmt.sub("", 240));
        assertEquals("", Fmt.sub("", 0));
    }
}
