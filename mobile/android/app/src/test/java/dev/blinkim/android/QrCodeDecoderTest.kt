package dev.blinkim.android

import com.google.zxing.BarcodeFormat
import com.google.zxing.qrcode.QRCodeWriter
import dev.blinkim.android.ui.screens.QrCodeDecoder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QrCodeDecoderTest {

    @Test
    fun decodesStandardTotpQrLuminance() {
        val payload = "otpauth://totp/BlinkIM:alice@example.com?secret=JBSWY3DPEHPK3PXP&issuer=BlinkIM"
        val (luma, size) = renderQrLuminance(payload, size = 320, inverted = false)
        assertEquals(payload, QrCodeDecoder().decodeLuminance(luma, size, size))
    }

    @Test
    fun decodesInvertedDarkModeQrLuminance() {
        val payload = "blinkim://pair?id=0578-291C&code=839201&ip=192.168.1.42&port=47820"
        val (luma, size) = renderQrLuminance(payload, size = 320, inverted = true)
        assertEquals(payload, QrCodeDecoder().decodeLuminance(luma, size, size))
    }

    @Test
    fun returnsNullForBlankFrame() {
        val blank = ByteArray(128 * 128) { 0xFF.toByte() }
        assertNull(QrCodeDecoder().decodeLuminance(blank, 128, 128))
    }

    @Test
    fun computesSampleSizeToBoundLargeGalleryImages() {
        assertEquals(1, QrCodeDecoder.computeSampleSize(1200, 900, 1600))
        assertEquals(2, QrCodeDecoder.computeSampleSize(4000, 3000, 1600))
        assertEquals(4, QrCodeDecoder.computeSampleSize(8000, 6000, 1600))
    }

    private fun renderQrLuminance(
        text: String,
        size: Int,
        inverted: Boolean,
    ): Pair<ByteArray, Int> {
        val matrix = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, size, size)
        val out = ByteArray(size * size)
        val dark = if (inverted) 0xF0.toByte() else 0x10.toByte()
        val light = if (inverted) 0x10.toByte() else 0xF0.toByte()
        for (y in 0 until size) {
            val rowOffset = y * size
            for (x in 0 until size) {
                out[rowOffset + x] = if (matrix.get(x, y)) dark else light
            }
        }
        return out to size
    }
}
