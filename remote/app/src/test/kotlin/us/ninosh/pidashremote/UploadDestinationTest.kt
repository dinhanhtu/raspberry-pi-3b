package us.ninosh.pidashremote

import org.junit.Assert.assertEquals
import org.junit.Test

class UploadDestinationTest {
    @Test
    fun theChosenFolderWinsEvenWhenItIsTheTop() {
        assertEquals("Rock/Live", uploadTarget("Rock/Live", "Jazz"))
        assertEquals("", uploadTarget("", "Jazz"))
    }

    @Test
    fun withoutAChoiceTheShownFolderIsUsedAndTheTopFallsBackToUploads() {
        assertEquals("Jazz", uploadTarget(null, "Jazz"))
        assertEquals(UPLOAD_FOLDER, uploadTarget(null, ""))
    }

    @Test
    fun aTypedFolderGoesUnderTheShownOneWithoutStraySlashes() {
        assertEquals("Rock/New", typedFolder("Rock", " /New/ "))
        assertEquals("New", typedFolder("", "New"))
        assertEquals("Rock", typedFolder("Rock", "  "))
        assertEquals("All music", targetLabel(""))
    }
}
