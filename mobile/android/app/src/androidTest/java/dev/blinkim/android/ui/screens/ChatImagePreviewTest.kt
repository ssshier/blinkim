package dev.blinkim.android.ui.screens

import android.graphics.Bitmap
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Rule
import org.junit.Test
import uniffi.blink_ffi.FfiImageAttachment

class ChatImagePreviewTest {
    @get:Rule val compose = createComposeRule()

    @Test fun pinchPanResetDoubleTapAndClose() {
        val cache = InstrumentationRegistry.getInstrumentation().targetContext.cacheDir
        val file = File.createTempFile("preview", ".png", cache)
        try {
            val bitmap = Bitmap.createBitmap(480, 320, Bitmap.Config.ARGB_8888)
            bitmap.eraseColor(android.graphics.Color.BLUE)
            file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            val image = FfiImageAttachment(ByteArray(32), file.name, file.absolutePath)
            var closed = false
            compose.setContent { ChatImagePreview(image) { closed = true } }
            compose.waitUntil(5000) { compose.onAllNodesWithText("100%").fetchSemanticsNodes().isNotEmpty() }
            val photo = compose.onNodeWithContentDescription(file.name)
            photo.performTouchInput {
                val start = Offset(width * 0.1f, 0f)
                pinch(center - start, center + start, center - start * 3f, center + start * 3f)
            }
            compose.onNodeWithText("100%").assertDoesNotExist()
            photo.performTouchInput { swipeLeft() }
            compose.onNodeWithContentDescription("重置缩放").performClick()
            compose.onNodeWithText("100%").assertIsDisplayed()
            photo.performTouchInput { doubleClick() }
            compose.onNodeWithText("250%").assertIsDisplayed()
            compose.onNodeWithContentDescription("关闭").performClick()
            compose.runOnIdle { check(closed) }
        } finally {
            file.delete()
        }
    }
}
