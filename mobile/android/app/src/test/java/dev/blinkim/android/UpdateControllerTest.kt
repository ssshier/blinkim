package dev.blinkim.android

import dev.blinkim.android.ui.i18n.BlinkLocale
import dev.blinkim.android.ui.i18n.blinkStringsFor
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.blink_ffi.FfiPendingUpdate
import uniffi.blink_ffi.FfiUpdatePlatform
import uniffi.blink_ffi.FfiUpdateReleaseInfo
import uniffi.blink_ffi.FfiUpdateStateKind
import uniffi.blink_ffi.FfiUpdateStatusSnapshot
import java.io.File

class UpdateControllerTest {

    private val strings = blinkStringsFor(BlinkLocale.EN_US)
    private val testScope = CoroutineScope(Dispatchers.Unconfined)
    private val currentVersion = AppVersionInfo(versionName = "0.2.0", versionCode = 2u)

    private class FakeApkInstaller(
        var canInstall: Boolean = true,
        var openSettingsOk: Boolean = true,
        var launchError: Throwable? = null,
    ) : UpdateApkInstaller {
        var openSettingsCalls = 0
        val launchedFiles = mutableListOf<File>()

        override fun canRequestPackageInstalls(): Boolean = canInstall
        override fun openUnknownSourcesSettings(): Boolean {
            openSettingsCalls += 1
            return openSettingsOk
        }

        override fun launchApkInstaller(apkFile: File): Result<Unit> {
            launchError?.let { return Result.failure(it) }
            launchedFiles += apkFile
            return Result.success(Unit)
        }
    }

    private fun sampleRelease(version: String = "0.3.0") = FfiUpdateReleaseInfo(
        version = version,
        publishedAt = "2026-12-30T10:00:00Z",
        releaseNotes = "Adds auto-update and cross-platform polish.",
        downloadUrl = "https://github.com/ssshier/blinkim/releases/download/v$version/BlinkIM-$version-android-universal.apk",
        sha256Hex = "a".repeat(64),
        sizeBytes = 51_200_000uL,
        versionCode = 3u,
    )

    private fun samplePending(path: String = "/data/user/0/dev.blinkim.android/files/blinkim-db/updates/0.3.0-BlinkIM.apk") =
        FfiPendingUpdate(
            version = "0.3.0",
            versionCode = 3u,
            platform = FfiUpdatePlatform.ANDROID_UNIVERSAL,
            artifactPath = path,
            sha256Hex = "a".repeat(64),
            sizeBytes = 51_200_000uL,
            attempts = 1u,
            createdAtMs = 1_700_000_000_000uL,
            lastError = null,
        )

    private fun newController(
        fake: FakeBlinkEngineGateway,
        state: MutableStateFlow<BlinkUiState>,
        installer: FakeApkInstaller = FakeApkInstaller(),
        persistedAuto: MutableList<Boolean> = mutableListOf(),
        toasts: MutableList<String> = mutableListOf(),
    ): UpdateController = UpdateController(
        scope = testScope,
        uiState = state,
        gatewayProvider = { fake },
        strings = { strings },
        appVersion = currentVersion,
        apkInstaller = installer,
        persistAutoCheckUpdates = { persistedAuto += it },
        onShowToast = { toasts += it },
        ioDispatcher = Dispatchers.Unconfined,
        mainDispatcher = Dispatchers.Unconfined,
    )

    @Test
    fun stateLifecycleIdleCheckingAvailableDownloadingReadyToInstall() {
        val fake = FakeBlinkEngineGateway()
        val state = MutableStateFlow(BlinkUiState(appVersionName = "0.2.0", appVersionCode = 2u))
        val toasts = mutableListOf<String>()
        val controller = newController(fake, state, toasts = toasts)
        val info = sampleRelease()
        val pending = samplePending()

        assertEquals(FfiUpdateStateKind.IDLE, state.value.updateStatus.kind)
        assertFalse(state.value.hasUpdateIndicator)

        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.CHECKING, true, null, null, 0uL, 0uL, null),
        )
        assertEquals(FfiUpdateStateKind.CHECKING, state.value.updateStatus.kind)
        assertFalse(state.value.hasUpdateIndicator)

        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.AVAILABLE, true, info, null, 0uL, info.sizeBytes, null),
        )
        assertEquals(FfiUpdateStateKind.AVAILABLE, state.value.updateStatus.kind)
        assertTrue(state.value.hasUpdateIndicator)

        controller.startDownload()
        assertEquals(1, fake.startUpdateDownloadCount)

        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.DOWNLOADING, true, info, null, 10_000_000uL, info.sizeBytes, null),
        )
        assertEquals(FfiUpdateStateKind.DOWNLOADING, state.value.updateStatus.kind)
        assertEquals(10_000_000uL, state.value.updateStatus.downloadedBytes)
        assertFalse(state.value.hasUpdateIndicator)

        controller.cancelDownload()
        assertEquals(1, fake.cancelUpdateDownloadCount)

        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.READY_TO_INSTALL, true, info, pending, info.sizeBytes, info.sizeBytes, null),
        )
        assertEquals(FfiUpdateStateKind.READY_TO_INSTALL, state.value.updateStatus.kind)
        assertTrue(state.value.hasUpdateIndicator)
        assertTrue(toasts.isEmpty())
    }

    @Test
    fun manualVsAutoCheckUpToDateAndErrorHandling() {
        val fake = FakeBlinkEngineGateway()
        val state = MutableStateFlow(BlinkUiState(appVersionName = "0.2.0", appVersionCode = 2u))
        val toasts = mutableListOf<String>()
        val controller = newController(fake, state, toasts = toasts)

        // Auto check settling to IDLE stays completely silent.
        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.CHECKING, false, null, null, 0uL, 0uL, null),
        )
        controller.onStatusChanged(idleUpdateStatusSnapshot())
        assertFalse(state.value.updateCheckedUpToDate)
        assertTrue(toasts.isEmpty())

        // Manual check settling to IDLE marks up-to-date and shows toast.
        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.CHECKING, true, null, null, 0uL, 0uL, null),
        )
        controller.onStatusChanged(idleUpdateStatusSnapshot())
        assertTrue(state.value.updateCheckedUpToDate)
        assertEquals(listOf(strings.update.statusUpToDate), toasts)

        // Auto check failure stays silent (no FAILED status).
        fake.checkForUpdatesError = IllegalStateException("offline")
        controller.checkForUpdates(manual = false)
        assertEquals(FfiUpdateStateKind.IDLE, state.value.updateStatus.kind)

        // Manual check failure surfaces FAILED(manual = true) with cleaned message.
        fake.checkForUpdatesError = IllegalStateException("reason=network unreachable")
        controller.checkForUpdates(manual = true)
        assertEquals(FfiUpdateStateKind.FAILED, state.value.updateStatus.kind)
        assertTrue(state.value.updateStatus.manual)
        assertEquals("network unreachable", state.value.updateStatus.errorMessage)
    }

    @Test
    fun installRedirectsToUnknownSourcesWhenNotPermittedThenContinuesOnResume() {
        val fake = FakeBlinkEngineGateway()
        val pending = samplePending()
        fake.prepareInstallResult = pending
        val info = sampleRelease()
        val state = MutableStateFlow(
            BlinkUiState(
                appVersionName = "0.2.0",
                appVersionCode = 2u,
                updateStatus = FfiUpdateStatusSnapshot(
                    FfiUpdateStateKind.READY_TO_INSTALL,
                    true,
                    info,
                    pending,
                    info.sizeBytes,
                    info.sizeBytes,
                    null,
                ),
            ),
        )
        val installer = FakeApkInstaller(canInstall = false)
        val toasts = mutableListOf<String>()
        val controller = newController(fake, state, installer = installer, toasts = toasts)

        // Permission not granted -> open unknown-sources settings, do NOT call prepareVerifiedUpdateInstall yet.
        controller.installVerifiedUpdate()
        assertEquals(1, installer.openSettingsCalls)
        assertTrue(fake.prepareInstallCalls.isEmpty())
        assertTrue(installer.launchedFiles.isEmpty())
        assertEquals(listOf(strings.update.permissionNeededToast), toasts)

        // User grants permission and returns to foreground -> resumes verified install automatically.
        installer.canInstall = true
        controller.onResumeForeground()
        assertEquals(listOf("0.2.0" to 2u), fake.prepareInstallCalls)
        assertEquals(listOf(File(pending.artifactPath)), installer.launchedFiles)
    }

    @Test
    fun installDirectlyTriggersVerifiedInstallerAndHandlesErrors() {
        val fake = FakeBlinkEngineGateway()
        val pending = samplePending()
        fake.prepareInstallResult = pending
        val state = MutableStateFlow(BlinkUiState(appVersionName = "0.2.0", appVersionCode = 2u))
        val installer = FakeApkInstaller(canInstall = true)
        val toasts = mutableListOf<String>()
        val controller = newController(fake, state, installer = installer, toasts = toasts)

        // Happy path when permission is already granted.
        controller.installVerifiedUpdate()
        assertEquals(0, installer.openSettingsCalls)
        assertEquals(listOf("0.2.0" to 2u), fake.prepareInstallCalls)
        assertEquals(listOf(File(pending.artifactPath)), installer.launchedFiles)
        assertTrue(toasts.isEmpty())

        // Installer Activity launch failure records install error in SDK.
        installer.launchError = IllegalStateException("no package installer")
        controller.installVerifiedUpdate()
        assertEquals(listOf("no package installer"), fake.recordedInstallErrors)
        assertEquals(1, toasts.size)

        // Secondary SHA-256 verification failure prevents launching APK and refreshes status.
        installer.launchError = null
        fake.prepareInstallError = IllegalStateException("reason=staged update SHA-256 verification failed")
        fake.updateStatusValue = FfiUpdateStatusSnapshot(
            FfiUpdateStateKind.FAILED,
            true,
            null,
            null,
            0uL,
            0uL,
            "staged update failed integrity verification",
        )
        controller.installVerifiedUpdate()
        assertEquals(1, installer.launchedFiles.size)
        assertEquals(FfiUpdateStateKind.FAILED, state.value.updateStatus.kind)
        assertEquals(2, toasts.size)
    }

    @Test
    fun startupCleanupRunsAndRespectsAutoCheckPreference() {
        val fake = FakeBlinkEngineGateway()
        val persisted = mutableListOf<Boolean>()
        val state = MutableStateFlow(
            BlinkUiState(
                locale = BlinkLocale.ZH_CN,
                appVersionName = "0.2.0",
                appVersionCode = 2u,
                autoCheckUpdates = true,
            ),
        )
        val controller = newController(fake, state, persistedAuto = persisted)

        controller.onEngineStarted(fake)
        assertEquals(listOf("zh-CN"), fake.updateLocaleCalls)
        assertEquals(listOf("0.2.0" to 2u), fake.startupCleanupCalls)
        assertEquals(listOf(Triple(false, "0.2.0", 2u)), fake.checkForUpdatesCalls)

        // Disabling auto-check persists preference and skips auto-check on startup.
        controller.setAutoCheckUpdates(false)
        assertEquals(listOf(false), persisted)
        assertFalse(state.value.autoCheckUpdates)
        fake.checkForUpdatesCalls.clear()
        controller.onEngineStarted(fake)
        assertTrue(fake.checkForUpdatesCalls.isEmpty())

        // When a staged READY_TO_INSTALL update survived cleanup, startup surfaces it without re-checking.
        controller.setAutoCheckUpdates(true)
        val pending = samplePending()
        fake.updateStatusValue = FfiUpdateStatusSnapshot(
            FfiUpdateStateKind.READY_TO_INSTALL,
            false,
            sampleRelease(),
            pending,
            pending.sizeBytes,
            pending.sizeBytes,
            null,
        )
        controller.onEngineStarted(fake)
        assertEquals(FfiUpdateStateKind.READY_TO_INSTALL, state.value.updateStatus.kind)
        assertTrue(fake.checkForUpdatesCalls.isEmpty())
        assertNull(state.value.toastMessage)
        assertTrue(state.value.showUpdateDialog)
    }

    @Test
    fun autoPopupShowsOncePerVersionPersistsLaterAndStripsMarkdownHeadings() {
        val fake = FakeBlinkEngineGateway()
        val state = MutableStateFlow(BlinkUiState(appVersionName = "0.2.0", appVersionCode = 2u))
        val persistedDismissed = mutableListOf<String?>()
        val controller = UpdateController(
            scope = testScope,
            uiState = state,
            gatewayProvider = { fake },
            strings = { strings },
            appVersion = currentVersion,
            apkInstaller = FakeApkInstaller(),
            persistAutoCheckUpdates = {},
            onShowToast = {},
            initialDismissedVersion = null,
            persistDismissedVersion = { persistedDismissed += it },
            ioDispatcher = Dispatchers.Unconfined,
            mainDispatcher = Dispatchers.Unconfined,
        )

        val v030 = sampleRelease("0.3.0")
        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.AVAILABLE, false, v030, null, 0uL, v030.sizeBytes, null),
        )
        assertTrue(state.value.showUpdateDialog)

        controller.dismissUpdateForLater()
        assertFalse(state.value.showUpdateDialog)
        assertEquals(listOf("0.3.0"), persistedDismissed)

        // Same version from background check does not re-open the dialog.
        controller.onStatusChanged(idleUpdateStatusSnapshot())
        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.AVAILABLE, false, v030, null, 0uL, v030.sizeBytes, null),
        )
        assertFalse(state.value.showUpdateDialog)

        // Newer version automatically pops once.
        val v031 = sampleRelease("0.3.1")
        controller.onStatusChanged(idleUpdateStatusSnapshot())
        controller.onStatusChanged(
            FfiUpdateStatusSnapshot(FfiUpdateStateKind.AVAILABLE, false, v031, null, 0uL, v031.sizeBytes, null),
        )
        assertTrue(state.value.showUpdateDialog)

        // Concise release notes parser strips raw Markdown headings & bullet prefixes.
        val notes = dev.blinkim.android.ui.screens.parseConciseReleaseNotes(
            "### Features\n- First item\n• Second item\n\n# Ignored\n* Third item",
        )
        assertEquals(listOf("First item", "Second item", "Third item"), notes)
    }
}
