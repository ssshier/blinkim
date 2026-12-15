package dev.blinkim.android.ui.screens

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class ChatImageTest {
    @Test fun keepsSmallImagesAtOriginalSize() {
        assertEquals(1, imageSampleSize(712, 468, 896))
        assertEquals(1, imageSampleSize(400, 672, 896))
    }

    @Test fun boundsBothThumbnailAndPreviewAllocations() {
        assertEquals(8, imageSampleSize(4032, 3024, 896))
        assertEquals(2, imageSampleSize(3024, 4032, 3072))
        assertEquals(128, imageSampleSize(65535, 1, 896))
    }

    @Test fun rejectsInvalidImageBoundsBeforeDecoding() {
        for (size in listOf(-1, 0, 65536, Int.MAX_VALUE)) {
            assertThrows(IllegalArgumentException::class.java) { imageSampleSize(1024, size, 896) }
        }
    }
}
