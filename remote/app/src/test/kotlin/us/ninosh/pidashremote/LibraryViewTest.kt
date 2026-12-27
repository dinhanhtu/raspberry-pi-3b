package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryViewTest {
    @Test fun foldersComeBeforeSongsAndSongsShowArtistAndTime() {
        val items = LibraryView.parse(Fixtures.value("browse_root.json")).items
        assertEquals(listOf("Jazz", "Rock", "Loose Track"), items.map { it.title })
        assertTrue(items[0].dir)
        assertFalse(items[2].dir)
        assertEquals("Solo \u00b7 1:00", items[2].sub)
        assertEquals("Loose.mp3", items[2].path)
    }

    @Test fun searchHitsAreSongs() {
        val items = LibraryView.parse(Fixtures.value("search.json")).items
        assertEquals(listOf("Jazz/Blue Hour.mp3"), items.map { it.path })
    }

    @Test fun aSecondReadOfTheSameFolderComparesEqual() {
        assertEquals(LibraryView.parse(Fixtures.value("browse.json")), LibraryView.parse(Fixtures.value("browse.json")))
    }

    @Test fun theTrailHasAStopForEveryFolderDown() {
        assertEquals(listOf(Crumb("All music", "")), crumbs(""))
        assertEquals(listOf(Crumb("All music", ""), Crumb("Rock", "Rock"), Crumb("Live", "Rock/Live")), crumbs("Rock/Live"))
    }

    @Test fun upGoesOneFolderAndStopsAtTheTop() {
        assertEquals("Rock", parentPath("Rock/Live"))
        assertEquals("", parentPath("Rock"))
        assertEquals("", parentPath(""))
    }
}
