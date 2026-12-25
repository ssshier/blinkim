package dev.blinkim.android.ui.screens

import android.app.Activity
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.os.Build
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.activity.compose.BackHandler
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import java.io.File
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import uniffi.blink_ffi.FfiImageAttachment

private val thumbnails = object : LruCache<String, Bitmap>(12 * 1024 * 1024) {
    override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
}
private val decodeSlots = Semaphore(2)

internal fun imageSampleSize(width: Int, height: Int, limit: Int): Int {
    require(width in 1..65535 && height in 1..65535 && limit > 0)
    var sample = 1
    while (maxOf(width, height) > limit.toLong() * sample) sample *= 2
    return sample
}

private fun decodeImage(path: String, limit: Int): Bitmap? {
    if (Build.VERSION.SDK_INT >= 28) {
        return ImageDecoder.decodeBitmap(ImageDecoder.createSource(File(path))) { decoder, info, _ ->
            decoder.setTargetSampleSize(imageSampleSize(info.size.width, info.size.height, limit))
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
    }
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(path, options)
    options.inSampleSize = imageSampleSize(options.outWidth, options.outHeight, limit)
    options.inJustDecodeBounds = false
    return BitmapFactory.decodeFile(path, options)
}

@Composable
internal fun rememberChatImage(path: String, thumbnail: Boolean): ImageBitmap? {
    var result by remember(path, thumbnail) {
        mutableStateOf(if (thumbnail) thumbnails.get(path)?.asImageBitmap() else null)
    }
    LaunchedEffect(path, thumbnail) {
        if (result != null) return@LaunchedEffect
        result = decodeSlots.withPermit {
            withContext(Dispatchers.IO) {
                try {
                    val bitmap = decodeImage(path, if (thumbnail) 896 else 3072)
                    if (bitmap != null && thumbnail) thumbnails.put(path, bitmap)
                    bitmap?.asImageBitmap()
                } catch (_: Exception) {
                    // A missing or corrupt attachment stays accessible as a file card.
                    null
                }
            }
        }
    }
    return result
}

@Composable
internal fun ChatImagePreview(image: FfiImageAttachment, onClose: () -> Unit) {
    val strings = LocalBlinkStrings.current
    val path = image.localPath ?: return
    val bitmap = rememberChatImage(path, thumbnail = false) ?: rememberChatImage(path, thumbnail = true)
    val view = LocalView.current
    DisposableEffect(view) {
        val controller = (view.context as? Activity)?.window?.let { WindowCompat.getInsetsController(it, view) }
        val lightStatus = controller?.isAppearanceLightStatusBars
        val lightNav = controller?.isAppearanceLightNavigationBars
        controller?.isAppearanceLightStatusBars = false
        controller?.isAppearanceLightNavigationBars = false
        onDispose {
            if (lightStatus != null) controller.isAppearanceLightStatusBars = lightStatus
            if (lightNav != null) controller.isAppearanceLightNavigationBars = lightNav
        }
    }
    BackHandler(onBack = onClose)
    Column(
        Modifier.fillMaxSize().background(Color.Black).systemBarsPadding().padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                image.fileName, Modifier.weight(1f).padding(start = 8.dp),
                color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            IconButton(onClick = onClose) { Icon(BlinkIcons.X, strings.actionClose, tint = Color.White) }
        }
        if (bitmap == null) {
            Box(Modifier.weight(1f), contentAlignment = Alignment.Center) {
                Text(strings.imageUnavailable, color = Color.White)
            }
        } else {
            ZoomableImage(bitmap, image.fileName)
        }
    }
}

@Composable
private fun ColumnScope.ZoomableImage(bitmap: ImageBitmap, name: String) {
    val strings = LocalBlinkStrings.current
    var zoom by remember { mutableFloatStateOf(1f) }
    var pan by remember { mutableStateOf(Offset.Zero) }

    BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().clipToBounds()) {
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        val fit = minOf(w / bitmap.width, h / bitmap.height)
        val center = Offset(w / 2, h / 2)
        fun transform(factor: Float, delta: Offset, pivot: Offset = center) {
            val next = (zoom * factor).coerceIn(1f, 6f)
            val shift = pan * (next / zoom) + (center - pivot) * (next / zoom - 1f) + delta
            val dx = ((bitmap.width * fit * next - w) / 2).coerceAtLeast(0f)
            val dy = ((bitmap.height * fit * next - h) / 2).coerceAtLeast(0f)
            pan = Offset(shift.x.coerceIn(-dx, dx), shift.y.coerceIn(-dy, dy))
            zoom = next
        }
        LaunchedEffect(w, h, zoom) { transform(1f, Offset.Zero) }
        Image(
            bitmap, name, contentScale = ContentScale.Fit,
            modifier = Modifier.fillMaxSize()
                .pointerInput(w, h, bitmap) {
                    detectTapGestures(onDoubleTap = { point ->
                        transform(if (zoom > 1f) 1f / zoom else 2.5f, Offset.Zero, point)
                    })
                }
                .pointerInput(w, h, bitmap) {
                    detectTransformGestures { centroid, delta, factor, _ ->
                        transform(factor, delta, centroid)
                    }
                }
                .graphicsLayer {
                    scaleX = zoom
                    scaleY = zoom
                    translationX = pan.x
                    translationY = pan.y
                },
        )
    }
    Row(
        Modifier.padding(top = 8.dp).background(Color.White.copy(alpha = 0.12f), CircleShape),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        IconButton(onClick = { zoom = (zoom / 1.5f).coerceAtLeast(1f) }, enabled = zoom > 1f) {
            Icon(BlinkIcons.Minus, strings.zoomOut, tint = Color.White.copy(alpha = if (zoom > 1f) 1f else 0.38f))
        }
        TextButton(
            onClick = { zoom = 1f; pan = Offset.Zero },
            modifier = Modifier.semantics { contentDescription = strings.resetZoom },
        ) { Text("${(zoom * 100).roundToInt()}%", color = Color.White) }
        IconButton(onClick = { zoom = (zoom * 1.5f).coerceAtMost(6f) }, enabled = zoom < 6f) {
            Icon(BlinkIcons.Plus, strings.zoomIn, tint = Color.White.copy(alpha = if (zoom < 6f) 1f else 0.38f))
        }
    }
}
