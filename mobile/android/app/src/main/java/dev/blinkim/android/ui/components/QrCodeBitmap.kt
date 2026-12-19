package dev.blinkim.android.ui.components

import android.graphics.Bitmap
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import com.google.zxing.qrcode.decoder.ErrorCorrectionLevel

data class QrMatrix(
    val size: Int,
    val modules: BooleanArray,
) {
    fun isDark(x: Int, y: Int): Boolean = modules[y * size + x]
}

/**
 * Pure JVM QR encoder (no Android framework dependency) so it can be verified directly
 * in `:app:testDebugUnitTest`.
 */
fun encodeQrMatrix(content: String): QrMatrix? {
    if (content.isBlank()) return null
    return runCatching {
        val hints = mapOf(
            EncodeHintType.CHARACTER_SET to "UTF-8",
            EncodeHintType.ERROR_CORRECTION to ErrorCorrectionLevel.M,
            EncodeHintType.MARGIN to 2,
        )
        val bitMatrix = QRCodeWriter().encode(content, BarcodeFormat.QR_CODE, 0, 0, hints)
        val size = bitMatrix.width
        val modules = BooleanArray(size * size)
        for (y in 0 until size) {
            for (x in 0 until size) {
                modules[y * size + x] = bitMatrix.get(x, y)
            }
        }
        QrMatrix(size = size, modules = modules)
    }.getOrNull()
}

fun generateQrImageBitmap(content: String, targetPx: Int = 512): ImageBitmap? {
    val matrix = encodeQrMatrix(content) ?: return null
    val scale = (targetPx / matrix.size).coerceAtLeast(2)
    val imgPx = matrix.size * scale
    val pixels = IntArray(imgPx * imgPx) { 0xFFFFFFFF.toInt() }
    val dark = 0xFF111827.toInt()
    for (y in 0 until matrix.size) {
        for (x in 0 until matrix.size) {
            if (matrix.isDark(x, y)) {
                val baseX = x * scale
                val baseY = y * scale
                for (dy in 0 until scale) {
                    val rowStart = (baseY + dy) * imgPx + baseX
                    for (dx in 0 until scale) {
                        pixels[rowStart + dx] = dark
                    }
                }
            }
        }
    }
    return runCatching {
        Bitmap.createBitmap(pixels, imgPx, imgPx, Bitmap.Config.ARGB_8888).asImageBitmap()
    }.getOrNull()
}
