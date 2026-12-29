package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FolderWalkTest {
    @Test
    fun onlyMusicIsKeptAndHiddenFilesAreNot() {
        assertTrue(isMusic("Song.FLAC"))
        assertTrue(isMusic("a.m4a"))
        assertFalse(isMusic("cover.jpg"))
        assertFalse(isMusic("notes.txt"))
        assertFalse(isMusic(".trashed-1.mp3"))
        assertFalse(isMusic("mp3"))
    }

    @Test
    fun foldersJoinWithOneSlashAndSkipEmptyParts() {
        assertEquals("Uploads/Album", joinFolder("Uploads", "Album"))
        assertEquals("Rock/Album/CD1", joinFolder("Rock", "Album", "CD1"))
        assertEquals("Album", joinFolder("", "Album", ""))
        assertEquals("", joinFolder("", ""))
    }
}
