package dev.blinkim.android.ui.screens

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.camera.core.ImageProxy
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.NotFoundException
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.nio.ByteBuffer
import kotlin.math.max

/**
 * Pure-Java ZXing QR code decoder used by [TotpScannerOverlay] for both live CameraX
 * YUV frames and gallery images (replaces MLKit native barcode libraries).
 *
 * Each instance holds a reusable [QRCodeReader] and scratch luminance buffer and should
 * be used on a single worker thread at a time.
 */
internal class QrCodeDecoder {
    private val reader = QRCodeReader()
    private var yBuffer = ByteArray(0)

    fun decodeCameraFrame(imageProxy: ImageProxy): String? {
        val plane = imageProxy.planes.firstOrNull() ?: return null
        val width = imageProxy.width
        val height = imageProxy.height
        if (width <= 0 || height <= 0) return null

        val yData = extractYPlane(
            buffer = plane.buffer,
            width = width,
            height = height,
            rowStride = plane.rowStride,
            pixelStride = plane.pixelStride,
        )
        return decodeLuminance(yData, width, height)
    }

    fun decodeLuminance(luminance: ByteArray, width: Int, height: Int): String? {
        if (width <= 0 || height <= 0 || luminance.size < width * height) return null
        val source = PlanarYUVLuminanceSource(
            luminance,
            width,
            height,
            0,
            0,
            width,
            height,
            false,
        )
        return decodeSource(source)
    }

    fun decodeBitmap(bitmap: Bitmap): String? {
        val width = bitmap.width
        val height = bitmap.height
        if (width <= 0 || height <= 0) return null
        val pixels = IntArray(width * height)
        bitmap.getPixels(pixels, 0, width, 0, 0, width, height)
        return decodeSource(RGBLuminanceSource(width, height, pixels))
    }

    fun decodeUri(context: Context, uri: Uri): String? {
        val resolver = context.contentResolver
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        resolver.openInputStream(uri)?.use { stream ->
            BitmapFactory.decodeStream(stream, null, bounds)
        } ?: return null
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null

        val decodeOpts = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, MAX_GALLERY_DIMENSION)
            inPreferredConfig = Bitmap.Config.ARGB_8888
        }
        val bitmap = resolver.openInputStream(uri)?.use { stream ->
            BitmapFactory.decodeStream(stream, null, decodeOpts)
        } ?: return null

        return try {
            decodeBitmap(bitmap)
        } finally {
            bitmap.recycle()
        }
    }

    private fun decodeSource(source: LuminanceSource): String? {
        // HybridBinarizer handles uneven lighting best; fall back to GlobalHistogramBinarizer
        // for low-contrast frames and an inverted source for dark-mode QR codes on screens.
        decodeBinary(BinaryBitmap(HybridBinarizer(source)))?.let { return it }
        decodeBinary(BinaryBitmap(GlobalHistogramBinarizer(source)))?.let { return it }
        return decodeBinary(BinaryBitmap(HybridBinarizer(source.invert())))
    }

    private fun decodeBinary(bitmap: BinaryBitmap): String? {
        return try {
            reader.decode(bitmap, DECODE_HINTS).text?.takeIf(String::isNotBlank)
        } catch (_: NotFoundException) {
            null
        } catch (_: ReaderException) {
            null
        } finally {
            reader.reset()
        }
    }

    private fun extractYPlane(
        buffer: ByteBuffer,
        width: Int,
        height: Int,
        rowStride: Int,
        pixelStride: Int,
    ): ByteArray {
        val required = width * height
        if (yBuffer.size < required) {
            yBuffer = ByteArray(required)
        }
        val duplicate = buffer.duplicate().apply { rewind() }
        if (pixelStride == 1 && rowStride == width) {
            duplicate.get(yBuffer, 0, required)
            return yBuffer
        }

        val rowBytes = ByteArray(rowStride)
        var dstOffset = 0
        for (row in 0 until height) {
            val rowStart = row * rowStride
            val remaining = duplicate.limit() - rowStart
            if (remaining <= 0) break
            duplicate.position(rowStart)
            val toRead = minOf(rowStride, remaining)
            duplicate.get(rowBytes, 0, toRead)
            if (pixelStride == 1) {
                val copyLen = minOf(width, toRead)
                System.arraycopy(rowBytes, 0, yBuffer, dstOffset, copyLen)
                dstOffset += width
            } else {
                for (col in 0 until width) {
                    val srcIdx = col * pixelStride
                    yBuffer[dstOffset++] = if (srcIdx < toRead) rowBytes[srcIdx] else 0
                }
            }
        }
        return yBuffer
    }

    companion object {
        private const val MAX_GALLERY_DIMENSION = 1600

        private val DECODE_HINTS: Map<DecodeHintType, Any> = mapOf(
            DecodeHintType.TRY_HARDER to true,
            DecodeHintType.ALSO_INVERTED to true,
            DecodeHintType.CHARACTER_SET to "UTF-8",
        )

        internal fun computeSampleSize(width: Int, height: Int, maxDimension: Int): Int {
            var sampleSize = 1
            var longest = max(width, height)
            while (longest / 2 >= maxDimension) {
                sampleSize *= 2
                longest /= 2
            }
            return sampleSize
        }
    }
}
