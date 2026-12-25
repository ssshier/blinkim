package dev.blinkim.android.ui.screens

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.util.Size
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.OptIn
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import dev.blinkim.android.ui.components.GlassCircleIconButton
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.delay
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

@OptIn(ExperimentalGetImage::class)
@kotlin.OptIn(ExperimentalLayoutApi::class)
@Composable
fun TotpScannerOverlay(
    onScannedUri: (String) -> String?,
    onManualEntry: () -> Unit,
    onDismiss: () -> Unit,
    title: String? = null,
    hint: String? = null,
    showManualEntry: Boolean = true,
) {
    val context = LocalContext.current
    val view = LocalView.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current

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

    var hasPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasPermission = granted
    }

    LaunchedEffect(Unit) {
        if (!hasPermission) {
            permissionLauncher.launch(Manifest.permission.CAMERA)
        }
    }

    var camera by remember { mutableStateOf<Camera?>(null) }
    var torchEnabled by remember { mutableStateOf(false) }
    var scanError by remember { mutableStateOf<String?>(null) }
    val handled = remember { AtomicBoolean(false) }

    val scanner = remember {
        val options = BarcodeScannerOptions.Builder()
            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
            .build()
        BarcodeScanning.getClient(options)
    }
    DisposableEffect(scanner) {
        onDispose {
            runCatching { scanner.close() }
        }
    }

    fun handleRawValue(raw: String) {
        if (!handled.compareAndSet(false, true)) return
        val err = onScannedUri(raw)
        if (err != null) {
            scanError = err
        }
    }

    LaunchedEffect(scanError) {
        if (scanError != null) {
            delay(2_400)
            scanError = null
            handled.set(false)
        }
    }

    val albumLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.PickVisualMedia(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        runCatching {
            val image = InputImage.fromFilePath(context, uri)
            scanner.process(image)
                .addOnSuccessListener { barcodes ->
                    val raw = barcodes.firstNotNullOfOrNull { it.rawValue?.takeIf(String::isNotBlank) }
                    if (raw == null) {
                        scanError = strings.totpScannerNoQr
                    } else {
                        handled.set(false)
                        handleRawValue(raw)
                    }
                }
                .addOnFailureListener {
                    scanError = strings.totpScannerNoQr
                }
        }.onFailure {
            scanError = strings.totpScannerNoQr
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .pointerInput(Unit) {},
    ) {
        if (hasPermission) {
            val previewView = remember(context) {
                PreviewView(context).apply {
                    scaleType = PreviewView.ScaleType.FILL_CENTER
                    implementationMode = PreviewView.ImplementationMode.COMPATIBLE
                }
            }
            AndroidView(
                factory = { previewView },
                modifier = Modifier.fillMaxSize(),
            )

            DisposableEffect(lifecycleOwner, previewView) {
                val executor = Executors.newSingleThreadExecutor()
                val mainExecutor = ContextCompat.getMainExecutor(context)
                val providerFuture = ProcessCameraProvider.getInstance(context)
                var boundProvider: ProcessCameraProvider? = null
                var disposed = false

                providerFuture.addListener({
                    if (disposed) return@addListener
                    val provider = runCatching { providerFuture.get() }.getOrNull() ?: return@addListener
                    boundProvider = provider
                    val preview = Preview.Builder().build().also {
                        it.surfaceProvider = previewView.surfaceProvider
                    }
                    val resolutionSelector = ResolutionSelector.Builder()
                        .setResolutionStrategy(
                            ResolutionStrategy(
                                Size(1280, 720),
                                ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
                            )
                        )
                        .build()
                    val analysis = ImageAnalysis.Builder()
                        .setResolutionSelector(resolutionSelector)
                        .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                        .build()
                    analysis.setAnalyzer(executor) { imageProxy ->
                        val mediaImage = imageProxy.image
                        if (mediaImage == null || handled.get()) {
                            imageProxy.close()
                            return@setAnalyzer
                        }
                        val inputImage = InputImage.fromMediaImage(
                            mediaImage,
                            imageProxy.imageInfo.rotationDegrees,
                        )
                        scanner.process(inputImage)
                            .addOnSuccessListener(mainExecutor) { barcodes ->
                                val raw = barcodes.firstNotNullOfOrNull {
                                    it.rawValue?.takeIf(String::isNotBlank)
                                }
                                if (raw != null) {
                                    handleRawValue(raw)
                                }
                            }
                            .addOnCompleteListener {
                                imageProxy.close()
                            }
                    }
                    runCatching {
                        provider.unbindAll()
                        camera = provider.bindToLifecycle(
                            lifecycleOwner,
                            CameraSelector.DEFAULT_BACK_CAMERA,
                            preview,
                            analysis,
                        )
                    }
                }, mainExecutor)

                onDispose {
                    disposed = true
                    runCatching { camera?.cameraControl?.enableTorch(false) }
                    camera = null
                    torchEnabled = false
                    runCatching { boundProvider?.unbindAll() }
                    executor.shutdown()
                }
            }

            ScannerViewfinderScrim(bracketColor = palette.primary)
        } else {
            ScannerPermissionCard(
                modifier = Modifier.align(Alignment.Center),
                onGrantPermission = { permissionLauncher.launch(Manifest.permission.CAMERA) },
            )
        }

        // Top controls
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            GlassCircleIconButton(
                onClick = onDismiss,
                icon = BlinkIcons.X,
                contentDescription = strings.actionClose,
                size = 42.dp,
                containerColor = Color.Black.copy(alpha = 0.5f),
                contentColor = Color.White,
                borderColor = Color.White.copy(alpha = 0.2f),
            )

            Text(
                text = title ?: strings.totpScannerTitle,
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = Color.White,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center,
                modifier = Modifier.weight(1f),
            )

            val hasFlash = camera?.cameraInfo?.hasFlashUnit() == true
            if (hasFlash) {
                GlassCircleIconButton(
                    onClick = {
                        val next = !torchEnabled
                        torchEnabled = next
                        runCatching { camera?.cameraControl?.enableTorch(next) }
                    },
                    icon = if (torchEnabled) BlinkIcons.FlashlightOff else BlinkIcons.Flashlight,
                    contentDescription = strings.totpScannerTorch,
                    size = 42.dp,
                    containerColor = if (torchEnabled) palette.primary else Color.Black.copy(alpha = 0.5f),
                    contentColor = if (torchEnabled) palette.onPrimary else Color.White,
                    borderColor = Color.White.copy(alpha = 0.2f),
                )
            } else {
                Spacer(Modifier.size(42.dp))
            }
        }

        // Bottom hint, error feedback, gallery & manual buttons
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 28.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            AnimatedVisibility(
                visible = scanError != null,
                enter = fadeIn(),
                exit = fadeOut(),
            ) {
                scanError?.let { err ->
                    Text(
                        text = err,
                        style = MaterialTheme.typography.bodySmall,
                        color = palette.onError,
                        textAlign = TextAlign.Center,
                        modifier = Modifier
                            .clip(RoundedCornerShape(14.dp))
                            .background(palette.error)
                            .padding(horizontal = 14.dp, vertical = 8.dp),
                    )
                }
            }

            if (hasPermission) {
                Text(
                    text = hint ?: strings.totpScannerHint,
                    style = MaterialTheme.typography.bodyMedium,
                    color = Color.White.copy(alpha = 0.85f),
                    textAlign = TextAlign.Center,
                    modifier = Modifier.padding(horizontal = 8.dp),
                )
            }

            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                ScannerActionPill(
                    icon = BlinkIcons.Image,
                    label = strings.totpScannerAlbum,
                    onClick = {
                        albumLauncher.launch(
                            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)
                        )
                    },
                )
                if (showManualEntry) {
                    ScannerActionPill(
                        icon = BlinkIcons.KeyRound,
                        label = strings.totpScannerManual,
                        onClick = onManualEntry,
                    )
                }
            }
        }
    }
}
