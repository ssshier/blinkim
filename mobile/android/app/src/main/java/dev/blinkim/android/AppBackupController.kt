package dev.blinkim.android

import android.net.Uri
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.blink_ffi.FfiAppBackupOptions
import java.io.File
import java.util.UUID

internal enum class AppBackupPassphraseError { TOO_SHORT, MISMATCH }

internal fun validateAppBackupPassphrase(
    passphrase: String,
    confirm: String? = null,
): AppBackupPassphraseError? {
    val trimmed = passphrase.trim()
    if (trimmed.codePointCount(0, trimmed.length) < 8) {
        return AppBackupPassphraseError.TOO_SHORT
    }
    if (confirm != null && passphrase != confirm) {
        return AppBackupPassphraseError.MISMATCH
    }
    return null
}

/** Formats UniFFI exceptions such as `reason=...` into clean toast copy. */
internal fun formatAppBackupError(t: Throwable, fallback: String): String {
    val raw = t.message?.trim().orEmpty()
    if (raw.isEmpty()) return fallback
    val cleaned = raw
        .substringAfter("reason=", missingDelimiterValue = raw)
        .removePrefix("Storage:")
        .removePrefix("Crypto:")
        .removePrefix("InvalidArgument:")
        .trim()
    return cleaned.ifEmpty { fallback }
}

internal class AppBackupController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val dataDirProvider: () -> String,
    private val cacheDirProvider: () -> File,
    private val copyFromUri: (Uri, File) -> Unit,
    private val copyToUri: (File, Uri) -> Unit,
    private val resolveDisplayName: (Uri) -> String?,
    private val onAfterMerge: () -> Unit,
    private val onShowToast: (String) -> Unit,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val mainDispatcher: CoroutineDispatcher = Dispatchers.Main.immediate,
) {
    private var inspectedTempFile: File? = null

    fun defaultBackupFilename(): String {
        val engine = gatewayProvider() ?: return "blinkim-backup.blinkbackup"
        val nowMs = System.currentTimeMillis().toULong()
        return runCatching { engine.defaultAppBackupFilename(engine.deviceName(), nowMs) }
            .getOrDefault("blinkim-backup.blinkbackup")
    }

    fun clearInspection() {
        inspectedTempFile?.delete()
        inspectedTempFile = null
        uiState.update { it.copy(appBackupSummary = null, appBackupSelectedName = null) }
    }

    fun exportToUri(
        uri: Uri,
        passphrase: String,
        includeIdentity: Boolean,
        includeBlobs: Boolean,
        includeClipboard: Boolean,
    ) = exportBackupWith(
        passphrase = passphrase,
        includeIdentity = includeIdentity,
        includeBlobs = includeBlobs,
        includeClipboard = includeClipboard,
        writeOut = { tempFile -> copyToUri(tempFile, uri) },
    )

    internal fun exportBackupWith(
        passphrase: String,
        includeIdentity: Boolean,
        includeBlobs: Boolean,
        includeClipboard: Boolean,
        writeOut: (File) -> Unit,
    ) {
        val engine = gatewayProvider() ?: return
        if (validateAppBackupPassphrase(passphrase) != null) {
            onShowToast(strings().appBackupPassphraseShort)
            return
        }
        scope.launch(ioDispatcher) {
            uiState.update { it.copy(isProcessingBackup = true) }
            val tempFile = File(cacheDirProvider(), "blink-export-${UUID.randomUUID()}.blinkbackup")
            try {
                val options = FfiAppBackupOptions(
                    includeIdentity = includeIdentity,
                    includeBlobs = includeBlobs,
                    includeClipboard = includeClipboard,
                )
                engine.exportAppBackupToFile(tempFile.absolutePath, passphrase, options)
                writeOut(tempFile)
                withContext(mainDispatcher) { onShowToast(strings().appBackupExportSuccess) }
            } catch (t: Throwable) {
                val msg = formatAppBackupError(t, strings().appBackupReadFailed)
                withContext(mainDispatcher) { onShowToast(msg) }
            } finally {
                tempFile.delete()
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun inspectFromUri(uri: Uri, passphrase: String) = inspectBackupWith(
        passphrase = passphrase,
        displayName = { resolveDisplayName(uri) ?: uri.lastPathSegment ?: "backup.blinkbackup" },
        readIn = { tempFile -> copyFromUri(uri, tempFile) },
    )

    internal fun inspectBackupWith(
        passphrase: String,
        displayName: () -> String,
        readIn: (File) -> Unit,
    ) {
        val engine = gatewayProvider() ?: return
        if (validateAppBackupPassphrase(passphrase) != null) {
            onShowToast(strings().appBackupPassphraseShort)
            return
        }
        scope.launch(ioDispatcher) {
            uiState.update { it.copy(isProcessingBackup = true) }
            val tempFile = File(cacheDirProvider(), "blink-restore-${UUID.randomUUID()}.blinkbackup")
            val name = displayName()
            try {
                readIn(tempFile)
                inspectedTempFile?.delete()
                inspectedTempFile = tempFile
                val summary = engine.inspectAppBackupFile(tempFile.absolutePath, passphrase)
                uiState.update {
                    it.copy(
                        appBackupSummary = summary,
                        appBackupSelectedName = name,
                    )
                }
            } catch (t: Throwable) {
                // Keep staged temp file so the user can retry with another passphrase without re-picking.
                uiState.update {
                    it.copy(
                        appBackupSummary = null,
                        appBackupSelectedName = name,
                    )
                }
                val msg = formatAppBackupError(t, strings().appBackupReadFailed)
                withContext(mainDispatcher) { onShowToast(msg) }
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun retryInspect(passphrase: String) {
        val engine = gatewayProvider() ?: return
        val tempFile = inspectedTempFile ?: return
        if (validateAppBackupPassphrase(passphrase) != null) {
            onShowToast(strings().appBackupPassphraseShort)
            return
        }
        scope.launch(ioDispatcher) {
            uiState.update { it.copy(isProcessingBackup = true) }
            try {
                val summary = engine.inspectAppBackupFile(tempFile.absolutePath, passphrase)
                uiState.update { it.copy(appBackupSummary = summary) }
            } catch (t: Throwable) {
                uiState.update { it.copy(appBackupSummary = null) }
                val msg = formatAppBackupError(t, strings().appBackupReadFailed)
                withContext(mainDispatcher) { onShowToast(msg) }
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun mergeInspected(passphrase: String, onSuccess: () -> Unit = {}) {
        val engine = gatewayProvider() ?: return
        val tempFile = inspectedTempFile ?: return
        if (validateAppBackupPassphrase(passphrase) != null) {
            onShowToast(strings().appBackupPassphraseShort)
            return
        }
        scope.launch(ioDispatcher) {
            uiState.update { it.copy(isProcessingBackup = true) }
            try {
                engine.mergeAppBackupFile(tempFile.absolutePath, passphrase)
                clearInspection()
                withContext(mainDispatcher) {
                    onAfterMerge()
                    onShowToast(strings().appBackupMergeSuccess)
                    onSuccess()
                }
            } catch (t: Throwable) {
                val msg = formatAppBackupError(t, strings().appBackupReadFailed)
                withContext(mainDispatcher) { onShowToast(msg) }
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun replaceIdentityWithInspected(passphrase: String, onSuccess: () -> Unit = {}) {
        val engine = gatewayProvider() ?: return
        val tempFile = inspectedTempFile ?: return
        if (validateAppBackupPassphrase(passphrase) != null) {
            onShowToast(strings().appBackupPassphraseShort)
            return
        }
        scope.launch(ioDispatcher) {
            uiState.update { it.copy(isProcessingBackup = true) }
            try {
                // Re-validate archive, passphrase, and identity BEFORE shutting down the live engine.
                val summary = engine.inspectAppBackupFile(tempFile.absolutePath, passphrase)
                if (!summary.includesIdentity) {
                    withContext(mainDispatcher) { onShowToast(strings().appBackupReadFailed) }
                    return@launch
                }
                engine.shutdown()
                engine.restoreAppBackupReplaceIdentity(
                    dataDir = dataDirProvider(),
                    archivePath = tempFile.absolutePath,
                    passphrase = passphrase,
                )
                clearInspection()
                uiState.update { it.copy(appBackupRestartRequired = true) }
                withContext(mainDispatcher) {
                    onShowToast(strings().appBackupRestartNotice)
                    onSuccess()
                }
            } catch (t: Throwable) {
                val msg = formatAppBackupError(t, strings().appBackupReadFailed)
                withContext(mainDispatcher) { onShowToast(msg) }
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }
}
