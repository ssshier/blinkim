package dev.blinkim.android

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.BlinkStrings
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.blink_ffi.FfiUpdateStateKind
import uniffi.blink_ffi.FfiUpdateStatusSnapshot
import java.io.File

internal interface UpdateApkInstaller {
    fun canRequestPackageInstalls(): Boolean
    fun openUnknownSourcesSettings(): Boolean
    fun launchApkInstaller(apkFile: File): Result<Unit>
}

internal class AndroidUpdateApkInstaller(
    private val context: Context,
) : UpdateApkInstaller {
    override fun canRequestPackageInstalls(): Boolean =
        runCatching { context.packageManager.canRequestPackageInstalls() }.getOrDefault(false)

    override fun openUnknownSourcesSettings(): Boolean = runCatching {
        val intent = Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
    }.isSuccess

    override fun launchApkInstaller(apkFile: File): Result<Unit> = runCatching {
        val authority = "${context.packageName}.update_fileprovider"
        val apkUri = FileProvider.getUriForFile(context, authority, apkFile)
        val intent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(apkUri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(intent)
    }
}

internal class UpdateController(
    private val scope: CoroutineScope,
    private val uiState: MutableStateFlow<BlinkUiState>,
    private val gatewayProvider: () -> BlinkEngineGateway?,
    private val strings: () -> BlinkStrings,
    private val appVersion: AppVersionInfo,
    private val apkInstaller: UpdateApkInstaller,
    private val persistAutoCheckUpdates: (Boolean) -> Unit,
    private val onShowToast: (String) -> Unit,
    initialDismissedVersion: String? = null,
    private val persistDismissedVersion: (String?) -> Unit = {},
    private val ioDispatcher: CoroutineDispatcher = Dispatchers.IO,
    private val mainDispatcher: CoroutineDispatcher = Dispatchers.Main.immediate,
) {
    @Volatile
    private var pendingInstallAfterPermission: Boolean = false

    @Volatile
    private var dismissedVersion: String? = initialDismissedVersion?.takeIf { it.isNotBlank() }

    @Volatile
    private var readyPromptedVersion: String? = null

    fun onEngineStarted(engine: BlinkEngineGateway) {
        runCatching { engine.setUpdateLocale(uiState.value.locale.code) }
        runCatching {
            engine.cleanupUpdatesOnStartup(appVersion.versionName, appVersion.versionCode)
        }
        val current = runCatching { engine.getUpdateStatus() }.getOrElse { idleUpdateStatusSnapshot() }
        val readyVer = current.takeIf { it.kind == FfiUpdateStateKind.READY_TO_INSTALL }?.activeVersion()
        val autoShowReady = readyVer != null && readyVer != dismissedVersion
        if (autoShowReady) {
            readyPromptedVersion = readyVer
        }
        uiState.update {
            it.copy(
                updateStatus = current,
                updateCheckedUpToDate = false,
                showUpdateDialog = autoShowReady,
            )
        }
        if (uiState.value.autoCheckUpdates && current.kind == FfiUpdateStateKind.IDLE) {
            runCatching {
                engine.checkForUpdates(
                    manual = false,
                    currentVersion = appVersion.versionName,
                    currentVersionCode = appVersion.versionCode,
                )
            }
        }
    }

    fun onStatusChanged(status: FfiUpdateStatusSnapshot) {
        val prev = uiState.value.updateStatus
        val wasManual = (prev.kind == FfiUpdateStateKind.CHECKING && prev.manual) || status.manual
        val finishedManualUpToDate =
            prev.kind == FfiUpdateStateKind.CHECKING && prev.manual && status.kind == FfiUpdateStateKind.IDLE
        val activeVer = status.activeVersion()
        val shouldOpenDialog = when (status.kind) {
            FfiUpdateStateKind.AVAILABLE ->
                wasManual || (activeVer != null && activeVer != dismissedVersion && prev.kind != FfiUpdateStateKind.AVAILABLE)
            FfiUpdateStateKind.READY_TO_INSTALL -> {
                val newlyReady = activeVer != null && activeVer != readyPromptedVersion
                if (newlyReady) readyPromptedVersion = activeVer
                newlyReady
            }
            else -> false
        }
        uiState.update { cur ->
            cur.copy(
                updateStatus = status,
                updateCheckedUpToDate = finishedManualUpToDate,
                showUpdateDialog = when {
                    status.kind == FfiUpdateStateKind.IDLE -> false
                    shouldOpenDialog -> true
                    else -> cur.showUpdateDialog
                },
            )
        }
        if (finishedManualUpToDate) {
            onShowToast(strings().update.statusUpToDate)
        }
    }

    fun openUpdateDialog() {
        val kind = uiState.value.updateStatus.kind
        if (kind != FfiUpdateStateKind.IDLE && kind != FfiUpdateStateKind.CHECKING) {
            uiState.update { it.copy(showUpdateDialog = true) }
        }
    }

    fun dismissUpdateForLater() {
        val ver = uiState.value.updateStatus.activeVersion()
        if (ver != null) {
            dismissedVersion = ver
            persistDismissedVersion(ver)
        }
        uiState.update { it.copy(showUpdateDialog = false) }
    }

    fun closeUpdateDialog() {
        if (uiState.value.updateStatus.kind == FfiUpdateStateKind.AVAILABLE) {
            dismissUpdateForLater()
        } else {
            uiState.update { it.copy(showUpdateDialog = false) }
        }
    }

    private fun FfiUpdateStatusSnapshot.activeVersion(): String? =
        info?.version?.takeIf { it.isNotBlank() } ?: pending?.version?.takeIf { it.isNotBlank() }

    fun onLocaleChanged(locale: BlinkLocale) {
        scope.launch(ioDispatcher) {
            runCatching { gatewayProvider()?.setUpdateLocale(locale.code) }
        }
    }

    fun setAutoCheckUpdates(enabled: Boolean) {
        persistAutoCheckUpdates(enabled)
        uiState.update { it.copy(autoCheckUpdates = enabled) }
    }

    fun checkForUpdates(manual: Boolean = true) {
        scope.launch(ioDispatcher) {
            val engine = gatewayProvider() ?: return@launch
            runCatching { engine.setUpdateLocale(uiState.value.locale.code) }
            runCatching {
                engine.checkForUpdates(
                    manual = manual,
                    currentVersion = appVersion.versionName,
                    currentVersionCode = appVersion.versionCode,
                )
            }.onFailure { err ->
                if (manual) {
                    val msg = cleanErrorMessage(err)
                    uiState.update {
                        it.copy(
                            updateStatus = FfiUpdateStatusSnapshot(
                                kind = FfiUpdateStateKind.FAILED,
                                manual = true,
                                info = it.updateStatus.info,
                                pending = it.updateStatus.pending,
                                downloadedBytes = 0uL,
                                totalBytes = 0uL,
                                errorMessage = msg,
                            ),
                            updateCheckedUpToDate = false,
                        )
                    }
                }
            }
        }
    }

    fun startDownload() {
        scope.launch(ioDispatcher) {
            val engine = gatewayProvider() ?: return@launch
            runCatching { engine.startUpdateDownload() }
                .onFailure { err ->
                    onShowToast(strings().update.downloadFailedToast(cleanErrorMessage(err)))
                }
        }
    }

    fun cancelDownload() {
        scope.launch(ioDispatcher) {
            runCatching { gatewayProvider()?.cancelUpdateDownload() }
        }
    }

    fun installVerifiedUpdate() {
        if (!apkInstaller.canRequestPackageInstalls()) {
            pendingInstallAfterPermission = true
            val opened = apkInstaller.openUnknownSourcesSettings()
            if (opened) {
                onShowToast(strings().update.permissionNeededToast)
            } else {
                pendingInstallAfterPermission = false
                onShowToast(strings().update.permissionSettingsFailedToast)
            }
            return
        }
        pendingInstallAfterPermission = false
        scope.launch(ioDispatcher) {
            val engine = gatewayProvider() ?: return@launch
            val pending = runCatching {
                engine.prepareVerifiedUpdateInstall(
                    currentVersion = appVersion.versionName,
                    currentVersionCode = appVersion.versionCode,
                )
            }.getOrElse { err ->
                val latest = runCatching { engine.getUpdateStatus() }.getOrNull()
                if (latest != null) {
                    uiState.update { it.copy(updateStatus = latest, updateCheckedUpToDate = false) }
                }
                onShowToast(strings().update.installFailedToast(cleanErrorMessage(err)))
                return@launch
            }
            val launchResult = withContext(mainDispatcher) {
                apkInstaller.launchApkInstaller(File(pending.artifactPath))
            }
            launchResult.onFailure { err ->
                val msg = cleanErrorMessage(err)
                runCatching { engine.recordUpdateInstallError(msg) }
                onShowToast(strings().update.installFailedToast(msg))
            }
        }
    }

    fun onResumeForeground() {
        if (!pendingInstallAfterPermission) return
        pendingInstallAfterPermission = false
        if (apkInstaller.canRequestPackageInstalls() &&
            uiState.value.updateStatus.kind == FfiUpdateStateKind.READY_TO_INSTALL
        ) {
            installVerifiedUpdate()
        }
    }

    private fun cleanErrorMessage(err: Throwable): String =
        err.message
            ?.trim()
            ?.removePrefix("reason=")
            ?.trim()
            ?.takeIf { it.isNotEmpty() }
            ?: err.javaClass.simpleName
}
