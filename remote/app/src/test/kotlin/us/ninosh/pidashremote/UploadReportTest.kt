package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class UploadReportTest {
    @Test
    fun aFolderUploadNamesTheSubfolderToTellApartTwoSongsOfOneName() {
        assertEquals("Disc 2/01.mp3", reportName("Disc 2", "01.mp3"))
        assertEquals("01.mp3", reportName("", "01.mp3"))
    }

    @Test
    fun aReportWithAnySongInItIsNotEmpty() {
        assertTrue(UploadReport().empty)
        assertFalse(UploadReport(there = listOf("a.mp3")).empty)
        assertFalse(UploadReport(failed = listOf("b.mp3" to "Not sent")).empty)
    }
}
