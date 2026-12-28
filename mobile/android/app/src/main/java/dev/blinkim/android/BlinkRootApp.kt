package dev.blinkim.android

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.invisibleToUser
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import dev.blinkim.android.ui.components.BlinkFloatingToast
import dev.blinkim.android.ui.components.FloatingGlassNavBar
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.MistGlassBackdrop
import dev.blinkim.android.ui.components.NavBarItemSpec
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.screens.ChatListScreen
import dev.blinkim.android.ui.screens.ConversationPickerDialog
import dev.blinkim.android.ui.screens.DeleteConversationDialog
import dev.blinkim.android.ui.screens.GroupInviteDialog
import dev.blinkim.android.ui.screens.GroupMembersDialog
import dev.blinkim.android.ui.screens.DevicesScreen
import dev.blinkim.android.ui.screens.PendingShareDialogHost
import dev.blinkim.android.ui.screens.UpdatePromptDialogHost
import dev.blinkim.android.ui.screens.SettingsScreen
import dev.blinkim.android.ui.screens.ToolboxScreen
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiConversationSummary

@Composable
internal fun BlinkRootApp(
    state: BlinkUiState,
    vm: BlinkViewModel,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val context = LocalContext.current
    val view = LocalView.current
    val saveableStateHolder = rememberSaveableStateHolder()
    var currentTab by rememberSaveable { mutableStateOf(BlinkTab.CHATS) }
    var scannerMode by rememberSaveable { mutableStateOf<ScannerMode?>(null) }
    var showTotpManualAdd by rememberSaveable { mutableStateOf(false) }
    var showAppBackupDialog by rememberSaveable { mutableStateOf(false) }
    var renderedDetailState by remember { mutableStateOf<BlinkUiState?>(null) }
    var renderedToolboxTool by remember { mutableStateOf<ToolboxTool?>(null) }
    var renderedAlert by remember { mutableStateOf<InAppMessageAlert?>(null) }

    if (state.activeConvId != null) {
        renderedDetailState = state
    }
    if (state.activeToolboxTool != null) {
        renderedToolboxTool = state.activeToolboxTool
    }
    if (state.inAppAlert != null) {
        renderedAlert = state.inAppAlert
    }

    // Keep system status/navigation bar icon polarity synced with the active theme only on changes.
    DisposableEffect(view, palette.isDark) {
        val window = (view.context as? Activity)?.window
        if (window != null) {
            val controller = WindowCompat.getInsetsController(window, view)
            controller.isAppearanceLightStatusBars = !palette.isDark
            controller.isAppearanceLightNavigationBars = !palette.isDark
        }
        onDispose {}
    }

    val notificationPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) {}

    LaunchedEffect(state.isReady) {
        if (!state.isReady || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return@LaunchedEffect
        val granted = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.POST_NOTIFICATIONS,
        ) == PackageManager.PERMISSION_GRANTED
        if (granted) return@LaunchedEffect
        val prefs = context.getSharedPreferences(PREFS_UI, Context.MODE_PRIVATE)
        if (!prefs.getBoolean(KEY_NOTIF_PERMISSION_REQUESTED, false)) {
            prefs.edit().putBoolean(KEY_NOTIF_PERMISSION_REQUESTED, true).apply()
            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    LaunchedEffect(state.locale) {
        BlinkNotifications.ensureChannel(context, strings)
    }

    LaunchedEffect(state.inAppAlert?.timestampMs) {
        val alert = state.inAppAlert ?: return@LaunchedEffect
        delay(3600L)
        if (state.inAppAlert.timestampMs == alert.timestampMs) {
            vm.dismissInAppAlert()
        }
    }

    // Keep the result tied to the queued download even if the user changes chats.
    val ready = state.readyFiles.firstOrNull()
    var pickingKey by rememberSaveable { mutableStateOf<String?>(null) }
    val savePicker = rememberLauncherForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (pickingKey == ready?.key) vm.saveDownloadedFile(uri)
        pickingKey = null
    }
    LaunchedEffect(ready?.key, lifecycleOwner) {
        if (ready == null || pickingKey == ready.key) return@LaunchedEffect
        lifecycleOwner.lifecycle.currentStateFlow.first { it.isAtLeast(Lifecycle.State.RESUMED) }
        pickingKey = ready.key
        try {
            savePicker.launch(state.fileLocations[ready.messageId])
        } catch (_: android.content.ActivityNotFoundException) {
            pickingKey = null
            vm.saveDownloadedFile(null, pickerFailed = true)
        }
    }

    var showGroupInvite by remember(state.activeConvId) { mutableStateOf(false) }
    var showGroupMembers by remember(state.activeConvId) { mutableStateOf(false) }
    val group = state.activeConversation
    if (showGroupInvite && group != null && group.convType == ConversationType.GROUP) {
        GroupInviteDialog(
            group = group,
            devices = state.devices,
            selfId = state.selfDeviceId,
            loadMembers = vm::loadGroupMembers,
            onCancel = { showGroupInvite = false },
            onConfirm = { selected ->
                showGroupInvite = false
                vm.inviteToGroup(group.convId, selected)
            },
        )
    }
    if (showGroupMembers && group != null && group.convType == ConversationType.GROUP) {
        GroupMembersDialog(
            group = group,
            devices = state.devices,
            selfId = state.selfDeviceId,
            selfName = state.deviceName,
            selfFingerprint = state.selfFingerprint,
            loadMembers = vm::loadGroupMembers,
            onDismiss = { showGroupMembers = false },
            onInvite = { showGroupInvite = true },
            onRemoveMember = { memberId -> vm.removeGroupMember(group.convId, memberId) },
            onRotateKey = { vm.rotateGroupKey(group.convId) },
            onLeaveGroup = { vm.leaveGroup(group.convId) },
        )
    }
    if (state.forwardMessageId != null) {
        ConversationPickerDialog(
            title = strings.dialogForwardTitle,
            conversations = state.conversations,
            onDismiss = { vm.dismissForwardMessage() },
            onSelect = { targetId -> vm.confirmForwardMessage(targetId) },
        )
    }
    PendingShareDialogHost(state = state, vm = vm)
    UpdatePromptDialogHost(state = state, vm = vm, suppressed = scannerMode != null || state.pendingShare != null || showAppBackupDialog)

    if (showAppBackupDialog) {
        dev.blinkim.android.ui.screens.AppBackupDialog(
            state = state,
            defaultBackupFilename = vm.appBackup::defaultBackupFilename,
            onExportToUri = vm.appBackup::exportToUri,
            onInspectFromUri = vm.appBackup::inspectFromUri,
            onRetryInspect = vm.appBackup::retryInspect,
            onMergeInspected = vm.appBackup::mergeInspected,
            onReplaceIdentity = vm.appBackup::replaceIdentityWithInspected,
            onClearInspection = vm.appBackup::clearInspection,
            onDismiss = { showAppBackupDialog = false },
        )
    }

    var deletionTarget by remember { mutableStateOf<FfiConversationSummary?>(null) }
    deletionTarget?.let { target ->
        DeleteConversationDialog(
            conversation = target,
            onCancel = { deletionTarget = null },
            onConfirm = {
                deletionTarget = null
                vm.deleteConversation(target.convId)
            },
        )
    }

    LaunchedEffect(state.keepAliveEnabled) {
        if (state.keepAliveEnabled) {
            BlinkKeepAliveService.start(context)
        } else {
            BlinkKeepAliveService.stop(context)
        }
    }

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> {
                    vm.onAppLifecycle(FfiAppLifecycleState.FOREGROUND)
                    vm.refreshTotpCodes()
                    vm.updater.onResumeForeground()
                    if (vm.uiState.value.keepAliveEnabled) {
                        BlinkKeepAliveService.start(context)
                    }
                }
                Lifecycle.Event.ON_PAUSE -> vm.onAppLifecycle(FfiAppLifecycleState.BACKGROUND)
                Lifecycle.Event.ON_STOP -> {
                    val bgState = if (vm.uiState.value.keepAliveEnabled) {
                        FfiAppLifecycleState.BACKGROUND
                    } else {
                        FfiAppLifecycleState.SUSPENDED
                    }
                    vm.onAppLifecycle(bgState)
                }
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    LaunchedEffect(state.toastMessage) {
        if (state.toastMessage == null) return@LaunchedEffect
        delay(2_400L)
        vm.consumeToast()
    }

    LaunchedEffect(state.activeConvId) {
        if (state.activeConvId != null) {
            scannerMode = null
            vm.closeToolboxTool()
            if (currentTab != BlinkTab.CHATS) {
                currentTab = BlinkTab.CHATS
            }
        }
    }

    // Automatically bring user to Devices tab if an incoming pairing or self-upgrade request arrives while not in a chat
    LaunchedEffect(state.incomingPairing, state.incomingSelfUpgrade) {
        if ((state.incomingPairing != null || state.incomingSelfUpgrade != null) && state.activeConvId == null) {
            scannerMode = null
            vm.closeToolboxTool()
            currentTab = BlinkTab.DEVICES
        }
    }

    val navItems = remember(strings, state.totalUnreadCount, state.onlinePeerCount, state.hasUpdateIndicator) {
        listOf(
            NavBarItemSpec(
                id = BlinkTab.CHATS.name,
                label = strings.navMessages,
                icon = BlinkIcons.MessageSquare,
                badgeCount = state.totalUnreadCount,
            ),
            NavBarItemSpec(
                id = BlinkTab.DEVICES.name,
                label = strings.navDevices,
                icon = BlinkIcons.MonitorSmartphone,
                badgeCount = state.onlinePeerCount,
            ),
            NavBarItemSpec(
                id = BlinkTab.TOOLBOX.name,
                label = strings.navToolbox,
                icon = BlinkIcons.LayoutGrid,
            ),
            NavBarItemSpec(
                id = BlinkTab.SETTINGS.name,
                label = strings.navSettings,
                icon = BlinkIcons.Settings,
                showDot = state.hasUpdateIndicator,
                dotContentDescription = strings.update.badgeDotContentDesc,
            ),
        )
    }
    val onSelectTab = remember {
        { id: String ->
            currentTab = BlinkTab.valueOf(id)
        }
    }

    MistGlassBackdrop {
        Box(modifier = Modifier.fillMaxSize()) {
            when {
                state.initError != null -> {
                    GlassCard(
                        modifier = Modifier
                            .align(Alignment.Center)
                            .padding(24.dp),
                        contentPadding = 22.dp,
                    ) {
                        Text(
                            text = strings.initFailed,
                            style = MaterialTheme.typography.titleMedium,
                            color = palette.error,
                        )
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = state.initError,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
                !state.isReady -> {
                    Column(
                        modifier = Modifier.align(Alignment.Center),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        CircularProgressIndicator(color = palette.primary)
                        Text(
                            text = strings.initLoading,
                            style = MaterialTheme.typography.bodyMedium,
                            color = palette.onSurfaceVariant,
                        )
                    }
                }
                else -> {
                    // Keep the tab layer mounted underneath full-screen detail overlays to preserve
                    // scroll state and avoid unmounting/flickering FloatingGlassNavBar on transitions.
                    val tabLayerOccluded = state.activeConvId != null || state.activeToolboxTool != null || scannerMode != null
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .then(
                                if (tabLayerOccluded) {
                                    Modifier.clearAndSetSemantics { invisibleToUser() }
                                } else {
                                    Modifier
                                },
                            ),
                    ) {
                        Crossfade(
                            targetState = currentTab,
                            animationSpec = tween(durationMillis = 140),
                            label = "tab_crossfade",
                        ) { tab ->
                            saveableStateHolder.SaveableStateProvider(tab.name) {
                                when (tab) {
                                    BlinkTab.CHATS -> ChatListScreen(
                                        state = state,
                                        onOpenConversation = { vm.openConversation(it) },
                                        onMarkReadConversation = { vm.markConversationRead(it) },
                                        onDeleteConversation = { deletionTarget = it },
                                        onSearchQueryChange = { vm.updateSearchQuery(it) },
                                        onFilterChange = { vm.setChatFilter(it) },
                                        onCreateGroup = { title, members -> vm.createGroup(title, members) },
                                        onConnectManual = { vm.connectManualAddress(it) },
                                        onTogglePinConversation = { conv, pinned -> vm.setConversationPinned(conv.convId, pinned) },
                                    )
                                    BlinkTab.DEVICES -> DevicesScreen(
                                        state = state,
                                        onRefresh = { vm.refreshAll() },
                                        onSearchQueryChange = { vm.updateDeviceSearchQuery(it) },
                                        onConnectManual = { vm.connectManualAddress(it) },
                                        onOpenDirectChat = {
                                            vm.openDirectChat(it)
                                            currentTab = BlinkTab.CHATS
                                        },
                                        onStartPairing = { vm.startPairing(it) },
                                        onRemoveDevice = vm::removeDevice,
                                        onConfirmPairing = { devId, pin, markAsSelf ->
                                            vm.confirmPairing(devId, pin, markAsSelf)
                                        },
                                        onDismissPairing = { vm.dismissPairingDialogs() },
                                        onRequestSelfUpgrade = { vm.requestSelfUpgrade(it) },
                                        onRespondSelfUpgrade = { devId, accept ->
                                            vm.respondSelfUpgrade(devId, accept)
                                        },
                                        onCancelSelfUpgrade = { vm.cancelSelfUpgrade(it) },
                                        onOpenPairingQr = { allowSelf -> vm.openPairingQr(allowSelf) },
                                        onDismissPairingQr = { vm.dismissPairingQr() },
                                        onOpenPairingScanner = { scannerMode = ScannerMode.PAIRING },
                                        onCopyPairingUri = { uri -> vm.copyPairingUri(uri) },
                                    )
                                    BlinkTab.TOOLBOX -> ToolboxScreen(
                                        state = state,
                                        onOpenTool = { vm.openToolboxTool(it) },
                                    )
                                    BlinkTab.SETTINGS -> SettingsScreen(
                                        state = state,
                                        onSetDeviceName = vm::setDeviceName,
                                        onSelectThemeMode = { vm.setThemeMode(it) },
                                        onSelectAccent = { vm.setAccent(it) },
                                        onSelectLocale = { vm.setLocale(it) },
                                        onToggleAutoClipboard = { vm.setAutoClipboardSync(it) },
                                        onCopyFingerprint = {
                                            vm.copyToSystemClipboard(state.selfFingerprint, isFingerprint = true)
                                        },
                                        onToggleKeepAlive = { vm.setKeepAliveEnabled(it) },
                                        onRefreshStorageStats = vm::refreshStorageStats,
                                        onCleanCache = vm::cleanBlobCache,
                                        onOpenAppBackup = { showAppBackupDialog = true },
                                        onToggleAutoCheckUpdates = vm.updater::setAutoCheckUpdates,
                                        onCheckForUpdates = { vm.updater.checkForUpdates(manual = true) },
                                        onStartUpdateDownload = vm.updater::startDownload,
                                        onCancelUpdateDownload = vm.updater::cancelDownload,
                                        onInstallUpdate = vm.updater::installVerifiedUpdate,
                                    )
                                }
                            }
                        }

                        FloatingGlassNavBar(
                            items = navItems,
                            selectedId = currentTab.name,
                            onSelect = onSelectTab,
                            modifier = Modifier.align(Alignment.BottomCenter),
                        )
                    }

                    BlinkRootOverlays(
                        vm = vm,
                        state = state,
                        renderedToolboxTool = renderedToolboxTool,
                        renderedDetailState = renderedDetailState,
                        scannerMode = scannerMode,
                        onScannerModeChange = { scannerMode = it },
                        showTotpManualAdd = showTotpManualAdd,
                        onShowTotpManualAddChange = { showTotpManualAdd = it },
                        onShowGroupInviteChange = { showGroupInvite = it },
                        onShowGroupMembersChange = { showGroupMembers = it },
                        onDeletionTargetChange = { deletionTarget = it },
                        onSelectChatsTab = { currentTab = BlinkTab.CHATS },
                    )
                }
            }

            BlinkInAppAlertBanner(
                state = state,
                renderedAlert = renderedAlert,
                onDismiss = { vm.dismissInAppAlert() },
                onOpenConversation = { convId ->
                    vm.dismissInAppAlert()
                    currentTab = BlinkTab.CHATS
                    vm.openConversation(convId)
                },
            )

            // Compact floating Mist Glass pill toast above floating nav bar or detail composer
            val toastBottomPadding = when {
                state.activeConvId != null -> 76.dp
                state.activeToolboxTool != null -> 20.dp
                else -> 88.dp
            }
            BlinkFloatingToast(
                message = state.toastMessage,
                onDismiss = { vm.consumeToast() },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .imePadding()
                    .navigationBarsPadding()
                    .padding(bottom = toastBottomPadding, start = 24.dp, end = 24.dp),
            )
        }
    }
}
