package dev.blinkim.android

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import android.provider.DocumentsContract
import android.webkit.MimeTypeMap
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiBlinkEvent
import uniffi.blink_ffi.FfiMessageView
import java.io.File
import java.util.Locale
import java.util.UUID

internal class ChatFileTransferController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val appProvider: () -> Application?,
    private val isForeground: () -> Boolean,
    private val persistFileLocation: (String, String) -> Unit,
    private val onRefreshMessages: (ByteArray, Boolean) -> Unit,
    private val onRefreshConversations: () -> Unit,
    private val onShowToast: (String) -> Unit,
    private val elapsedRealtimeMs: () -> Long = { SystemClock.elapsedRealtime() },
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private val downloadJobsLock = Any()
    private val downloadJobs = mutableMapOf<String, Job>()
    private val transferSamples = mutableMapOf<String, Pair<Int, Long>>()

    fun downloadFile(message: FfiMessageView) {
        val engine = gatewayProvider() ?: return
        val file = message.file ?: return
        val key = file.blake3Hash.toHexPrefix(32)
        if (message.isRecalled || key in uiState.value.downloading) return
        uiState.update { it.copy(downloading = it.downloading + key) }
        val job = scope.launch(ioDispatcher) {
            try {
                // Small attachments may already be transferring automatically. Join
                // that transfer before requesting missing chunks from the sender.
                var requested = false
                var lastProgress = elapsedRealtimeMs()
                var received = file.receivedChunks
                while (true) {
                    val blob = engine.findBlob(file.blake3Hash)
                    val path = blob?.localPath
                    if (path != null) {
                        val source = File(path)
                        check(source.isFile && source.length().toULong() == file.sizeBytes)
                        val name = file.fileName.substringAfterLast('/').substringAfterLast('\\')
                            .filterNot { it.isISOControl() }.trim().ifBlank { "attachment.bin" }
                        val ready = ReadyFile(key, message.msgId.toHexPrefix(16), name, source)
                        uiState.update { it.copy(readyFiles = it.readyFiles + ready) }
                        break
                    }
                    val now = elapsedRealtimeMs()
                    if (blob != null && blob.receivedChunks > received) {
                        received = blob.receivedChunks
                        lastProgress = now
                    }
                    if (!requested && (key !in uiState.value.transferProgress || now - lastProgress >= 3000)) {
                        engine.requestMessageDownload(message.msgId)
                        requested = true
                        lastProgress = now
                    }
                    check(now - lastProgress < 30_000)
                    delay(350)
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                synchronized(transferSamples) { transferSamples.remove(key) }
                uiState.update {
                    it.copy(
                        downloading = it.downloading - key,
                        transferProgress = it.transferProgress - key,
                        transferSpeed = it.transferSpeed - key,
                    )
                }
                onShowToast(strings().downloadFailed)
            } finally {
                synchronized(downloadJobsLock) { downloadJobs.remove(key) }
            }
        }
        synchronized(downloadJobsLock) { downloadJobs[key] = job }
    }

    fun cancelDownload(blake3Hash: ByteArray) {
        val engine = gatewayProvider() ?: return
        val key = blake3Hash.toHexPrefix(32)
        synchronized(downloadJobsLock) { downloadJobs.remove(key) }?.cancel()
        synchronized(transferSamples) { transferSamples.remove(key) }
        uiState.update {
            it.copy(
                downloading = it.downloading - key,
                transferProgress = it.transferProgress - key,
                transferSpeed = it.transferSpeed - key,
            )
        }
        scope.launch(ioDispatcher) {
            runCatching { engine.cancelDownload(blake3Hash, true) }
            uiState.value.activeConvId?.let { onRefreshMessages(it, isForeground()) }
            onShowToast(strings().toastDownloadCancelled)
        }
    }

    fun refreshStorageStats() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.blobStorageStats() }.onSuccess { stats ->
                uiState.update { it.copy(storageStats = stats) }
            }
        }
    }

    fun cleanBlobCache() {
        val engine = gatewayProvider() ?: return
        if (uiState.value.isCleaningCache) return
        uiState.update { it.copy(isCleaningCache = true) }
        scope.launch(ioDispatcher) {
            try {
                val report = engine.runBlobGc(0uL, 0uL)
                val stats = runCatching { engine.blobStorageStats() }.getOrNull()
                uiState.update {
                    it.copy(
                        storageStats = stats ?: it.storageStats,
                        isCleaningCache = false,
                    )
                }
                val msg = if (report.freedBytes > 0uL) {
                    "${strings().toastCacheCleaned} ${formatStorageBytes(report.freedBytes)}"
                } else {
                    strings().toastCacheNothing
                }
                onShowToast(msg)
            } catch (err: Exception) {
                uiState.update { it.copy(isCleaningCache = false) }
                onShowToast(err.message ?: strings().toastActionFailed)
            }
        }
    }

    fun saveDownloadedFile(tree: Uri?, pickerFailed: Boolean = false) {
        val ready = uiState.value.readyFiles.firstOrNull() ?: return
        uiState.update { it.copy(readyFiles = it.readyFiles.drop(1)) }
        scope.launch(ioDispatcher) {
            try {
                if (tree != null) {
                    val app = checkNotNull(appProvider())
                    val resolver = app.contentResolver
                    val folder = DocumentsContract.buildDocumentUriUsingTree(
                        tree, DocumentsContract.getTreeDocumentId(tree),
                    )
                    val extension = ready.name.substringAfterLast('.', "").lowercase(Locale.ROOT)
                    val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension)
                        ?: "application/octet-stream"
                    val uri = checkNotNull(DocumentsContract.createDocument(resolver, folder, mime, ready.name))
                    try {
                        val bytes = ready.source.inputStream().use { input ->
                            checkNotNull(resolver.openOutputStream(uri, "w")).use { output ->
                                input.copyTo(output, bufferSize = 256 * 1024)
                            }
                        }
                        check(bytes == ready.source.length())
                    } catch (error: Exception) {
                        runCatching { DocumentsContract.deleteDocument(resolver, uri) }
                        throw error
                    }
                    // Reopen this directory after restart without retaining write access.
                    runCatching { resolver.takePersistableUriPermission(tree, Intent.FLAG_GRANT_READ_URI_PERMISSION) }
                    persistFileLocation(ready.messageId, folder.toString())
                    uiState.update {
                        it.copy(fileLocations = it.fileLocations + (ready.messageId to folder))
                    }
                    onShowToast(strings().fileSaved)
                } else if (pickerFailed) {
                    onShowToast(strings().saveFileFailed)
                }
            } catch (_: Exception) {
                onShowToast(strings().saveFileFailed)
            } finally {
                uiState.update { it.copy(downloading = it.downloading - ready.key) }
            }
        }
    }

    fun sendPickedFile(uri: Uri) {
        val engine = gatewayProvider() ?: return
        val convId = uiState.value.activeConvId ?: return
        scope.launch(ioDispatcher) {
            runCatching {
                sendUriToConversation(engine, convId, uri)
            }.onSuccess {
                onRefreshMessages(convId, isForeground())
                onRefreshConversations()
                onShowToast(strings().toastFileSent)
            }.onFailure { err ->
                onShowToast(err.message ?: strings().toastActionFailed)
            }
        }
    }

    fun sendUriToConversation(engine: BlinkEngineGateway, convId: ByteArray, uri: Uri) {
        val app = checkNotNull(appProvider())
        val name = File(resolveDisplayName(app, uri)).name
        require(name.isNotBlank() && name != "." && name != "..")
        val mime = app.contentResolver.getType(uri)
        val suffix = if (File(name).extension.isEmpty() && mime?.startsWith("image/") == true) {
            MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
        } else null
        // The SDK can hard-link the source into its blob cache. Never overwrite it.
        val outDir = File(app.cacheDir, "outgoing/${UUID.randomUUID()}").apply { mkdirs() }
        val outFile = File(outDir, if (suffix == null) name else "$name.$suffix")
        var keepStaged = false
        try {
            app.contentResolver.openInputStream(uri)?.use { input ->
                outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
            } ?: error("Cannot read selected file")
            val sent = engine.sendFile(convId, outFile.absolutePath)
            val storedPath = sent.file?.localPath ?: sent.image?.localPath
            keepStaged = storedPath == outFile.absolutePath
        } finally {
            if (!keepStaged) {
                outFile.delete()
                outDir.delete()
            }
        }
    }

    fun handleTransferProgress(
        event: FfiBlinkEvent.TransferProgress,
        batch: EventRefreshBatch<FfiMessageView>?,
    ) {
        val key = event.blake3Hash.toHexPrefix(32)
        val received = event.receivedChunks.toInt()
        val total = event.totalChunks.toInt()
        val done = total > 0 && received >= total
        val speedBps: Long? = if (done) {
            synchronized(transferSamples) { transferSamples.remove(key) }
            null
        } else {
            val now = elapsedRealtimeMs()
            synchronized(transferSamples) {
                val prev = transferSamples[key]
                if (prev == null) {
                    transferSamples[key] = received to now
                    null
                } else {
                    val dtMs = now - prev.second
                    val delta = received - prev.first
                    if (dtMs >= 150L && delta > 0) {
                        transferSamples[key] = received to now
                        val inst = (delta.toDouble() * TRANSFER_CHUNK_BYTES * 1000.0) / dtMs
                        val old = uiState.value.transferSpeed[key]
                        if (old != null) (old * 0.6 + inst * 0.4).toLong() else inst.toLong()
                    } else null
                }
            }
        }
        uiState.update { state ->
            val next = state.transferProgress.toMutableMap()
            val nextSpeed = state.transferSpeed.toMutableMap()
            if (done) {
                next.remove(key)
                nextSpeed.remove(key)
            } else {
                next[key] = received to total
                if (speedBps != null) nextSpeed[key] = speedBps
            }
            state.copy(transferProgress = next, transferSpeed = nextSpeed)
        }
        if (done) {
            if (batch != null) {
                batch.markActiveMessagesDirty()
            } else {
                uiState.value.activeConvId?.let { onRefreshMessages(it, isForeground()) }
            }
        }
    }
}
