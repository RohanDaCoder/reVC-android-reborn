package com.revc.game.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * Self-check for the progress math the update screen displays: percentage
 * and ETA must be exact (they are read straight off the wire counters) and
 * must stay null when the server sent no total length.
 */
class UpdateDownloaderProgressTest {

    @Test
    fun percentIsBytesOverTotal() {
        assertEquals(50, UpdateDownloader.Progress(50, 100, 0).percent)
        assertEquals(0, UpdateDownloader.Progress(0, 100, 0).percent)
        assertEquals(100, UpdateDownloader.Progress(100, 100, 0).percent)
    }

    @Test
    fun percentIsNullWithoutUsableTotal() {
        assertNull(UpdateDownloader.Progress(10, null, 5).percent)
        assertNull(UpdateDownloader.Progress(10, 0, 5).percent)
        assertNull(UpdateDownloader.Progress(10, -1, 5).percent)
    }

    @Test
    fun etaIsRemainingOverSpeed() {
        assertEquals(2L, UpdateDownloader.Progress(50, 100, 25).etaSeconds)
        assertEquals(0L, UpdateDownloader.Progress(100, 100, 25).etaSeconds)
    }

    @Test
    fun etaIsNullWhenUnknowable() {
        assertNull(UpdateDownloader.Progress(50, null, 25).etaSeconds) // no total
        assertNull(UpdateDownloader.Progress(50, 100, 0).etaSeconds)   // no speed
    }
}
