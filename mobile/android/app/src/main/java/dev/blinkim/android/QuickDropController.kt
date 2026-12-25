package dev.blinkim.android

import android.app.Application
import android.content.ContentValues
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiQuickDropDirection
import uniffi.blink_ffi.FfiQuickDropReceivePolicy
import uniffi.blink_ffi.FfiQuickDropSessionView
import uniffi.blink_ffi.FfiQuickDropStatus
import java.io.File
import java.util.Collections
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

internal class QuickDropController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val appProvider: () -> Application?,
    private val onOpenToolboxTool: (ToolboxTool) -> Unit,
    private val onShowToast: (String) -> Unit,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
) {
    private val quickDropExportedSessions = Collections.synchronizedSet(mutableSetOf<String>())
    private val quickDropStagingDirs = ConcurrentHashMap<String, File>()

    fun refreshQuickDrop() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            val sessions = runCatching { engine.listQuickDropSessions() }.getOrDefault(emptyList())
            val policy = runCatching { engine.quickDropReceivePolicy() }
                .getOrDefault(FfiQuickDropReceivePolicy.AUTO_ACCEPT_SELF)
            uiState.update { it.copy(quickDropSessions = sessions, quickDropPolicy = policy) }
        }
    }

    fun selectQuickDropTarget(deviceId: ByteArray) {
        uiState.update { it.copy(quickDropTargetDeviceId = deviceId) }
    }

    fun setQuickDropPolicy(policy: FfiQuickDropReceivePolicy) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.setQuickDropReceivePolicy(policy) }.onSuccess {
                uiState.update { it.copy(quickDropPolicy = policy) }
            }
        }
    }

    fun sendQuickDropUris(targetDeviceId: ByteArray, uris: List<Uri>) {
        val engine = gatewayProvider() ?: return
        val app = appProvider() ?: return
        if (uris.isEmpty()) return
        uiState.update { it.copy(isSendingQuickDrop = true, quickDropTargetDeviceId = targetDeviceId) }
        scope.launch(ioDispatcher) {
            val stageDir = File(app.cacheDir, "quickdrop_out/${UUID.randomUUID()}").apply { mkdirs() }
            try {
                val stagedPaths = mutableListOf<String>()
                for (uri in uris) {
                    val rawName = File(resolveDisplayName(app, uri)).name
                    val baseName = if (rawName.isNotBlank() && rawName != "." && rawName != "..") rawName else "file"
                    val mime = app.contentResolver.getType(uri)
                    val suffix = if (File(baseName).extension.isEmpty() && mime?.startsWith("image/") == true) {
                        MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
                    } else null
                    val finalName = if (suffix == null) baseName else "$baseName.$suffix"
                    val outFile = uniqueStagingFile(stageDir, finalName)
                    app.contentResolver.openInputStream(uri)?.use { input ->
                        outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
                    } ?: continue
                    stagedPaths.add(outFile.absolutePath)
                }
                if (stagedPaths.isEmpty()) error("No readable files selected")
                val session = engine.sendQuickDrop(targetDeviceId, stagedPaths)
                quickDropStagingDirs[cacheKey(session.sessionId)] = stageDir
                refreshQuickDrop()
                onShowToast(strings().qdSentToast)
            } catch (err: Exception) {
                stageDir.deleteRecursively()
                onShowToast(err.message ?: strings().toastActionFailed)
            } finally {
                uiState.update { it.copy(isSendingQuickDrop = false) }
            }
        }
    }

    fun sendQuickDropFolder(targetDeviceId: ByteArray, treeUri: Uri) {
        val engine = gatewayProvider() ?: return
        val app = appProvider() ?: return
        uiState.update { it.copy(isSendingQuickDrop = true, quickDropTargetDeviceId = targetDeviceId) }
        scope.launch(ioDispatcher) {
            val stageDir = File(app.cacheDir, "quickdrop_out/${UUID.randomUUID()}").apply { mkdirs() }
            try {
                val docId = DocumentsContract.getTreeDocumentId(treeUri)
                val rootDocUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, docId)
                val rootName = File(resolveDisplayName(app, rootDocUri)).name.ifBlank { "folder" }
                val rootOut = File(stageDir, rootName).apply { mkdirs() }
                val copied = copyDocumentTree(app, treeUri, docId, rootOut)
                if (copied == 0) error("Selected folder is empty")
                val session = engine.sendQuickDrop(targetDeviceId, listOf(rootOut.absolutePath))
                quickDropStagingDirs[cacheKey(session.sessionId)] = stageDir
                refreshQuickDrop()
                onShowToast(strings().qdSentToast)
            } catch (err: Exception) {
                stageDir.deleteRecursively()
                onShowToast(err.message ?: strings().toastActionFailed)
            } finally {
                uiState.update { it.copy(isSendingQuickDrop = false) }
            }
        }
    }

    fun respondQuickDrop(sessionId: ByteArray, accept: Boolean) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.respondQuickDrop(sessionId, accept, null) }
                .onSuccess { refreshQuickDrop() }
                .onFailure { err -> onShowToast(err.message ?: strings().toastActionFailed) }
        }
    }

    fun cancelQuickDrop(sessionId: ByteArray) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.cancelQuickDrop(sessionId) }
                .onSuccess {
                    quickDropStagingDirs.remove(cacheKey(sessionId))?.deleteRecursively()
                    refreshQuickDrop()
                }
        }
    }

    fun clearQuickDropHistory() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.clearQuickDropHistory() }
            refreshQuickDrop()
        }
    }

    fun confirmIncomingShareViaQuickDrop(targetDeviceId: ByteArray) {
        val share = uiState.value.pendingShare ?: return
        uiState.update { it.copy(pendingShare = null) }
        if (share.uris.isEmpty()) return
        onOpenToolboxTool(ToolboxTool.QUICK_DROP)
        sendQuickDropUris(targetDeviceId, share.uris)
    }

    fun handleQuickDropTerminal(session: FfiQuickDropSessionView) {
        val key = cacheKey(session.sessionId)
        if (session.direction == FfiQuickDropDirection.SENDING &&
            session.status != FfiQuickDropStatus.PENDING_OFFER &&
            session.status != FfiQuickDropStatus.TRANSFERRING
        ) {
            quickDropStagingDirs.remove(key)?.deleteRecursively()
        }
        if (session.direction == FfiQuickDropDirection.RECEIVING &&
            session.status == FfiQuickDropStatus.COMPLETED &&
            quickDropExportedSessions.add(key)
        ) {
            scope.launch(ioDispatcher) {
                exportQuickDropFilesToDownloads(session.savedPaths, session.saveDir)
            }
        }
    }

    private fun copyDocumentTree(app: Application, treeUri: Uri, parentDocId: String, destDir: File): Int {
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
        )
        var count = 0
        app.contentResolver.query(childrenUri, projection, null, null, null)?.use { cursor ->
            while (cursor.moveToNext()) {
                val childId = cursor.getString(0) ?: continue
                val rawName = cursor.getString(1)?.let { File(it).name } ?: continue
                if (rawName.isBlank() || rawName == "." || rawName == "..") continue
                val mime = cursor.getString(2).orEmpty()
                if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                    val subDir = File(destDir, rawName).apply { mkdirs() }
                    count += copyDocumentTree(app, treeUri, childId, subDir)
                } else {
                    val docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, childId)
                    val outFile = uniqueStagingFile(destDir, rawName)
                    app.contentResolver.openInputStream(docUri)?.use { input ->
                        outFile.outputStream().use { output -> input.copyTo(output, bufferSize = 256 * 1024) }
                        count += 1
                    }
                }
            }
        }
        return count
    }

    private fun uniqueStagingFile(dir: File, name: String): File {
        var candidate = File(dir, name)
        if (!candidate.exists()) return candidate
        val dot = name.lastIndexOf('.')
        val stem = if (dot > 0) name.substring(0, dot) else name
        val ext = if (dot > 0) name.substring(dot) else ""
        var idx = 1
        while (candidate.exists()) {
            candidate = File(dir, "$stem ($idx)$ext")
            idx += 1
        }
        return candidate
    }

    private fun exportQuickDropFilesToDownloads(savedPaths: List<String>, saveDir: String?) {
        val app = appProvider() ?: return
        val resolver = app.contentResolver
        val baseRoot = saveDir?.let { File(it) }
        for (path in savedPaths) {
            val src = File(path)
            if (!src.isFile) continue
            val relParent = if (baseRoot != null) {
                runCatching { src.parentFile?.relativeTo(baseRoot)?.path }.getOrNull().orEmpty()
            } else ""
            val subFolder = if (relParent.isNotBlank() && relParent != ".") "BlinkIM/$relParent" else "BlinkIM"
            val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(src.extension.lowercase())
                ?: "application/octet-stream"
            runCatching {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, src.name)
                        put(MediaStore.Downloads.MIME_TYPE, mime)
                        put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/$subFolder")
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val destUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    if (destUri != null) {
                        resolver.openOutputStream(destUri)?.use { out ->
                            src.inputStream().use { inp -> inp.copyTo(out, bufferSize = 256 * 1024) }
                        }
                        val done = ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }
                        resolver.update(destUri, done, null, null)
                    }
                } else {
                    @Suppress("DEPRECATION")
                    val dlDir = File(
                        Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS),
                        subFolder,
                    )
                    dlDir.mkdirs()
                    val outFile = uniqueStagingFile(dlDir, src.name)
                    src.inputStream().use { inp ->
                        outFile.outputStream().use { out -> inp.copyTo(out, bufferSize = 256 * 1024) }
                    }
                }
            }
        }
    }
}
