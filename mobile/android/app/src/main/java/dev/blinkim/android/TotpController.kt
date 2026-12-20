package dev.blinkim.android

import android.net.Uri
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.blink_ffi.FfiTotpAlgorithm

internal class TotpController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val writeSensitiveClipboard: (String) -> Unit,
    private val writeUriBytes: (Uri, ByteArray) -> Unit,
    private val readUriBytes: (Uri) -> ByteArray,
    private val onShowToast: (String) -> Unit,
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val nowEpochSec: () -> Long = { System.currentTimeMillis() / 1000L },
) {
    fun refreshTotpCodesSync(engine: BlinkEngineGateway) {
        val nowSec = nowEpochSec()
        runCatching { engine.listTotpCodes(nowSec.toULong()) }.onSuccess { list ->
            uiState.update { it.copy(totpCodes = list, totpFetchedAtSec = nowSec) }
        }
    }

    fun refreshTotpCodes() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            refreshTotpCodesSync(engine)
        }
    }

    fun updateTotpSearchQuery(query: String) {
        uiState.update { it.copy(totpSearchQuery = query) }
    }

    fun toggleTotpMask() {
        uiState.update { it.copy(totpMasked = !it.totpMasked) }
    }

    fun previewTotpUri(rawUri: String): String? {
        val engine = gatewayProvider() ?: return strings().totpScannerInvalidQr
        val uri = rawUri.trim()
        if (uri.startsWith("otpauth-migration://", ignoreCase = true)) {
            return runCatching { engine.importGoogleAuthenticatorMigration(uri) }
                .fold(
                    onSuccess = { report ->
                        scope.launch(ioDispatcher) {
                            refreshTotpCodesSync(engine)
                        }
                        onShowToast(
                            strings().totpBackupImported(
                                report.imported.toInt(),
                                report.skippedDuplicates.toInt(),
                                report.skippedInvalid.toInt(),
                            ),
                        )
                        null
                    },
                    onFailure = { err -> err.message ?: strings().totpScannerInvalidQr },
                )
        }
        val nowSec = nowEpochSec()
        return runCatching { engine.previewTotpUri(uri, nowSec.toULong()) }
            .fold(
                onSuccess = { preview ->
                    uiState.update {
                        it.copy(totpPendingPreview = PendingTotpPreview(uri, preview, nowSec))
                    }
                    null
                },
                onFailure = { err ->
                    val msg = err.message.orEmpty()
                    when {
                        msg.contains("HOTP", ignoreCase = true) ->
                            strings().totpScannerHotpUnsupported
                        else -> strings().totpScannerInvalidQr
                    }
                },
            )
    }

    fun refreshTotpPreview() {
        val engine = gatewayProvider() ?: return
        val pending = uiState.value.totpPendingPreview ?: return
        scope.launch(ioDispatcher) {
            val nowSec = nowEpochSec()
            runCatching { engine.previewTotpUri(pending.uri, nowSec.toULong()) }.onSuccess { preview ->
                uiState.update { current ->
                    if (current.totpPendingPreview?.uri == pending.uri) {
                        current.copy(totpPendingPreview = PendingTotpPreview(pending.uri, preview, nowSec))
                    } else {
                        current
                    }
                }
            }
        }
    }

    fun dismissTotpPreview() {
        uiState.update { it.copy(totpPendingPreview = null) }
    }

    fun confirmTotpPreview(issuer: String, account: String, note: String, replaceDuplicate: Boolean) {
        val engine = gatewayProvider() ?: return
        val pending = uiState.value.totpPendingPreview ?: return
        scope.launch(ioDispatcher) {
            val dupId = pending.preview.duplicateEntryId
            val res = runCatching {
                if (replaceDuplicate && dupId != null) {
                    val existingPinned = uiState.value.totpCodes
                        .firstOrNull { it.id.contentEquals(dupId) }?.pinned ?: false
                    engine.updateTotpEntry(dupId, issuer.trim(), account.trim(), note.trim(), existingPinned)
                    true
                } else {
                    engine.addTotpFromUri(
                        pending.uri,
                        issuer.trim().ifEmpty { null },
                        account.trim().ifEmpty { null },
                        note.trim(),
                    )
                    false
                }
            }
            res.onSuccess { updated ->
                uiState.update { it.copy(totpPendingPreview = null) }
                refreshTotpCodesSync(engine)
                onShowToast(if (updated) strings().totpToastUpdated else strings().totpToastAdded)
            }.onFailure { err ->
                onShowToast(err.message ?: strings().totpScannerInvalidQr)
            }
        }
    }

    fun addTotpManual(
        issuer: String,
        account: String,
        secretOrUri: String,
        algorithm: FfiTotpAlgorithm,
        digits: UByte,
        period: UInt,
        note: String,
    ) {
        val engine = gatewayProvider() ?: return
        val trimmed = secretOrUri.trim()
        scope.launch(ioDispatcher) {
            runCatching {
                if (trimmed.startsWith("otpauth://", ignoreCase = true)) {
                    engine.addTotpFromUri(
                        trimmed,
                        issuer.trim().ifEmpty { null },
                        account.trim().ifEmpty { null },
                        note.trim(),
                    )
                } else {
                    engine.addTotpManual(
                        issuer.trim(),
                        account.trim(),
                        trimmed,
                        algorithm,
                        digits,
                        period,
                        note.trim(),
                    )
                }
            }.onSuccess {
                refreshTotpCodesSync(engine)
                onShowToast(strings().totpToastAdded)
            }.onFailure { err ->
                onShowToast(err.message ?: strings().totpScannerInvalidQr)
            }
        }
    }

    fun updateTotpEntry(id: ByteArray, issuer: String, account: String, note: String, pinned: Boolean) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.updateTotpEntry(id, issuer.trim(), account.trim(), note.trim(), pinned) }
                .onSuccess {
                    refreshTotpCodesSync(engine)
                    onShowToast(strings().totpToastUpdated)
                }
                .onFailure { err -> onShowToast(err.message ?: "Update failed") }
        }
    }

    fun togglePinTotp(id: ByteArray, pinned: Boolean) {
        val engine = gatewayProvider() ?: return
        val entry = uiState.value.totpCodes.firstOrNull { it.id.contentEquals(id) } ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.updateTotpEntry(entry.id, entry.issuer, entry.account, entry.note, pinned) }
                .onSuccess { refreshTotpCodesSync(engine) }
                .onFailure { err -> onShowToast(err.message ?: "Update failed") }
        }
    }

    fun deleteTotpEntry(id: ByteArray) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.deleteTotpEntry(id) }
                .onSuccess {
                    refreshTotpCodesSync(engine)
                    onShowToast(strings().totpToastDeleted)
                }
                .onFailure { err -> onShowToast(err.message ?: "Delete failed") }
        }
    }

    fun copyTotpCode(code: String) {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching {
                // Suppress clipboard anti-loop before writing so OTP codes never sync to ClipboardHub.
                engine.suppressClipboardSyncText(code)
                writeSensitiveClipboard(code)
            }.onSuccess {
                onShowToast(strings().totpToastCopied)
            }.onFailure { err ->
                onShowToast(err.message ?: "Copy failed")
            }
        }
    }

    fun syncTotpVaultNow() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.syncTotpVaultNow() }
                .onSuccess { onShowToast(strings().totpToastSynced) }
                .onFailure { err -> onShowToast(err.message ?: "Sync failed") }
        }
    }

    fun exportTotpBackupToUri(uri: Uri, passphrase: String, includeIdentity: Boolean) {
        val engine = gatewayProvider() ?: return
        if (uiState.value.isProcessingBackup) return
        uiState.update { it.copy(isProcessingBackup = true) }
        scope.launch(ioDispatcher) {
            try {
                val archive = engine.exportTotpBackup(passphrase, includeIdentity)
                writeUriBytes(uri, archive)
                onShowToast(strings().totpBackupExported)
            } catch (err: Exception) {
                onShowToast(err.message ?: "Backup export failed")
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun importTotpBackupFromUri(uri: Uri, passphrase: String) {
        val engine = gatewayProvider() ?: return
        if (uiState.value.isProcessingBackup) return
        uiState.update { it.copy(isProcessingBackup = true) }
        scope.launch(ioDispatcher) {
            try {
                val bytes = readUriBytes(uri)
                val report = engine.importTotpBackup(bytes, passphrase)
                refreshTotpCodesSync(engine)
                onShowToast(
                    strings().totpBackupImported(
                        report.imported.toInt(),
                        report.skippedDuplicates.toInt(),
                        report.skippedInvalid.toInt(),
                    ),
                )
            } catch (err: Exception) {
                onShowToast(err.message ?: "Backup import failed")
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun importTotpBatchText(rawText: String) {
        val engine = gatewayProvider() ?: return
        val parsed = parseTotpBatchInput(rawText)
        if (parsed.isEmpty) return
        if (uiState.value.isProcessingBackup) return
        uiState.update { it.copy(isProcessingBackup = true) }
        scope.launch(ioDispatcher) {
            try {
                var imported = 0
                var duplicates = 0
                var invalid = parsed.invalidCount
                if (parsed.otpauthUris.isNotEmpty()) {
                    val report = engine.importTotpUris(parsed.otpauthUris)
                    imported += report.imported.toInt()
                    duplicates += report.skippedDuplicates.toInt()
                    invalid += report.skippedInvalid.toInt()
                }
                for (migUri in parsed.migrationUris) {
                    runCatching { engine.importGoogleAuthenticatorMigration(migUri) }
                        .onSuccess { report ->
                            imported += report.imported.toInt()
                            duplicates += report.skippedDuplicates.toInt()
                            invalid += report.skippedInvalid.toInt()
                        }
                        .onFailure { invalid += 1 }
                }
                refreshTotpCodesSync(engine)
                onShowToast(strings().totpBackupImported(imported, duplicates, invalid))
            } catch (err: Exception) {
                onShowToast(err.message ?: "Batch import failed")
            } finally {
                uiState.update { it.copy(isProcessingBackup = false) }
            }
        }
    }

    fun exportTotpUrisToClipboard() {
        val engine = gatewayProvider() ?: return
        scope.launch(ioDispatcher) {
            runCatching { engine.exportTotpUris() }
                .onSuccess { uris ->
                    if (uris.isEmpty()) {
                        onShowToast(strings().totpBackupEmptyExport)
                        return@onSuccess
                    }
                    val joined = uris.joinToString("\n")
                    engine.suppressClipboardSyncText(joined)
                    writeSensitiveClipboard(joined)
                    onShowToast(strings().totpBackupUrisCopied(uris.size))
                }
                .onFailure { err -> onShowToast(err.message ?: "Export URIs failed") }
        }
    }
}
