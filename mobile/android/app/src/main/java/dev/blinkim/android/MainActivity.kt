package dev.blinkim.android

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.provider.DocumentsContract
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.invisibleToUser
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import dev.blinkim.android.ui.components.CountBadge
import dev.blinkim.android.ui.components.FloatingGlassNavBar
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.MistGlassBackdrop
import dev.blinkim.android.ui.components.NavBarItemSpec
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.i18n.blinkStringsFor
import dev.blinkim.android.ui.screens.ChatDetailScreen
import dev.blinkim.android.ui.screens.ChatListScreen
import dev.blinkim.android.ui.screens.ConversationPickerDialog
import dev.blinkim.android.ui.screens.DeleteConversationDialog
import dev.blinkim.android.ui.screens.GroupInviteDialog
import dev.blinkim.android.ui.screens.GroupMembersDialog
import dev.blinkim.android.ui.screens.DevicesScreen
import dev.blinkim.android.ui.screens.SettingsScreen
import dev.blinkim.android.ui.screens.ToolboxDetailScreen
import dev.blinkim.android.ui.screens.ToolboxScreen
import dev.blinkim.android.ui.screens.TotpScannerOverlay
import dev.blinkim.android.ui.theme.BlinkTheme
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiConversationSummary

private enum class BlinkTab {
    CHATS,
    DEVICES,
    TOOLBOX,
    SETTINGS,
}

private enum class ScannerMode {
    TOTP,
    PAIRING,
}

internal const val PREFS_UI = "blink_ui_prefs"
private const val KEY_NOTIF_PERMISSION_REQUESTED = "notif_permission_requested"

class MainActivity : ComponentActivity() {
    private val viewModel: BlinkViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
        }
        handleLaunchIntent(intent)
        setContent {
            val state by viewModel.uiState.collectAsState()
            val strings = remember(state.locale) { blinkStringsFor(state.locale) }
            BlinkTheme(themeMode = state.themeMode, accent = state.accent) {
                CompositionLocalProvider(LocalBlinkStrings provides strings) {
                    BlinkRootApp(state = state, vm = viewModel)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleLaunchIntent(intent)
    }

    private fun handleLaunchIntent(intent: Intent?) {
        if (intent == null) return
        val convHex = intent.getStringExtra(BlinkNotifications.EXTRA_CONVERSATION_ID)
        if (convHex != null) {
            intent.removeExtra(BlinkNotifications.EXTRA_CONVERSATION_ID)
            viewModel.openConversationFromNotification(convHex)
            return
        }
        val share = extractSharePayload(intent)
        if (share != null) {
            intent.action = Intent.ACTION_MAIN
            intent.removeExtra(Intent.EXTRA_TEXT)
            intent.removeExtra(Intent.EXTRA_SUBJECT)
            intent.removeExtra(Intent.EXTRA_STREAM)
            viewModel.submitIncomingShare(share)
        }
    }
}

@Composable
private fun BlinkRootApp(
    state: BlinkUiState,
    vm: BlinkViewModel,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val context = LocalContext.current
    val view = LocalView.current
    val snackbarHostState = remember { SnackbarHostState() }
    val saveableStateHolder = rememberSaveableStateHolder()
    var currentTab by rememberSaveable { mutableStateOf(BlinkTab.CHATS) }
    var scannerMode by rememberSaveable { mutableStateOf<ScannerMode?>(null) }
    var showTotpManualAdd by rememberSaveable { mutableStateOf(false) }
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
    if (state.pendingShare != null && state.isReady) {
        val qdPeers = remember(state.devices, state.selfDeviceId, state.pendingShare) {
            if (state.pendingShare.uris.isNotEmpty()) {
                sortQuickDropOnlinePeers(state.devices, state.selfDeviceId)
            } else emptyList()
        }
        ConversationPickerDialog(
            title = strings.dialogShareTitle,
            conversations = state.conversations,
            onDismiss = { vm.dismissIncomingShare() },
            onSelect = { targetId -> vm.confirmIncomingShare(targetId) },
            quickDropDevices = qdPeers,
            onSelectQuickDrop = if (qdPeers.isNotEmpty()) { devId -> vm.confirmIncomingShareViaQuickDrop(devId) } else null,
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
                    if (vm.uiState.value.keepAliveEnabled) {
                        BlinkKeepAliveService.start(context)
                    }
                }
                Lifecycle.Event.ON_PAUSE -> vm.onAppLifecycle(FfiAppLifecycleState.BACKGROUND)
                Lifecycle.Event.ON_STOP -> vm.onAppLifecycle(FfiAppLifecycleState.SUSPENDED)
                else -> Unit
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    LaunchedEffect(state.toastMessage) {
        val msg = state.toastMessage ?: return@LaunchedEffect
        snackbarHostState.showSnackbar(msg)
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

    val navItems = remember(strings, state.totalUnreadCount, state.onlinePeerCount) {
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

                    // Registered after the tab host so it intercepts Back when a toolbox tool detail is open.
                    BackHandler(enabled = state.activeToolboxTool != null && state.activeConvId == null) {
                        vm.closeToolboxTool()
                    }

                    AnimatedVisibility(
                        visible = state.activeToolboxTool != null,
                        enter = slideInHorizontally(
                            animationSpec = tween(durationMillis = 230, easing = FastOutSlowInEasing),
                            initialOffsetX = { fullWidth -> fullWidth / 3 },
                        ) + fadeIn(animationSpec = tween(durationMillis = 160)),
                        exit = slideOutHorizontally(
                            animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
                            targetOffsetX = { fullWidth -> fullWidth / 3 },
                        ) + fadeOut(animationSpec = tween(durationMillis = 150)),
                    ) {
                        val activeTool = state.activeToolboxTool ?: renderedToolboxTool
                        if (activeTool != null) {
                            val toolboxOccluded = state.activeConvId != null || scannerMode != null
                            MistGlassBackdrop(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .pointerInput(Unit) {}
                                    .then(
                                        if (toolboxOccluded) {
                                            Modifier.clearAndSetSemantics { invisibleToUser() }
                                        } else {
                                            Modifier
                                        },
                                    ),
                            ) {
                                ToolboxDetailScreen(
                                    tool = activeTool,
                                    state = state,
                                    isTotpVisible = state.activeToolboxTool == ToolboxTool.TOTP && state.activeConvId == null && scannerMode == null,
                                    onBack = { vm.closeToolboxTool() },
                                    onOpenScanner = { scannerMode = ScannerMode.TOTP },
                                    onRequestManualAdd = { showTotpManualAdd = true },
                                    showManualAddDialog = showTotpManualAdd,
                                    onDismissManualAdd = { showTotpManualAdd = false },
                                    onTotpSearchChange = { vm.updateTotpSearchQuery(it) },
                                    onToggleTotpMask = { vm.toggleTotpMask() },
                                    onRefreshTotpCodes = { vm.refreshTotpCodes() },
                                    onCopyTotpCode = { _, code -> vm.copyTotpCode(code) },
                                    onTogglePinTotp = { id, pinned -> vm.togglePinTotp(id, pinned) },
                                    onAddTotpManual = { issuer, account, secretOrUri, algorithm, digits, period, note ->
                                        vm.addTotpManual(issuer, account, secretOrUri, algorithm, digits, period, note)
                                    },
                                    onConfirmTotpPreview = { issuer, account, note, replaceDuplicate ->
                                        vm.confirmTotpPreview(issuer, account, note, replaceDuplicate)
                                    },
                                    onRefreshTotpPreview = { vm.refreshTotpPreview() },
                                    onDismissTotpPreview = { vm.dismissTotpPreview() },
                                    onUpdateTotpEntry = { id, issuer, account, note, pinned ->
                                        vm.updateTotpEntry(id, issuer, account, note, pinned)
                                    },
                                    onDeleteTotpEntry = { vm.deleteTotpEntry(it) },
                                    onSyncTotpNow = { vm.syncTotpVaultNow() },
                                    onExportTotpBackupToUri = { uri, pass, incId ->
                                        vm.exportTotpBackupToUri(uri, pass, incId)
                                    },
                                    onImportTotpBackupFromUri = { uri, pass ->
                                        vm.importTotpBackupFromUri(uri, pass)
                                    },
                                    onImportTotpBatchText = { vm.importTotpBatchText(it) },
                                    onExportTotpUrisToClipboard = { vm.exportTotpUrisToClipboard() },
                                    onClipSearchChange = { vm.updateClipSearchQuery(it) },
                                    onClipFilterChange = { vm.setClipFilter(it) },
                                    onToggleAutoClipSync = { vm.setAutoClipboardSync(it) },
                                    onPushClipboard = { vm.pushClipboardToActiveChat() },
                                    onCopyClipText = { vm.copyToSystemClipboard(it) },
                                    onForwardClipToChat = { vm.forwardClipboardToChat(it) },
                                    onQdSelectTarget = { vm.selectQuickDropTarget(it) },
                                    onQdSetPolicy = { vm.setQuickDropPolicy(it) },
                                    onQdSendFiles = { devId, uris -> vm.sendQuickDropUris(devId, uris) },
                                    onQdSendFolder = { devId, tree -> vm.sendQuickDropFolder(devId, tree) },
                                    onQdRespondOffer = { sid, accept -> vm.respondQuickDrop(sid, accept) },
                                    onQdCancelSession = { sid -> vm.cancelQuickDrop(sid) },
                                    onQdClearHistory = { vm.clearQuickDropHistory() },
                                )
                            }
                        }
                    }

                    // Registered after the tab host so it always intercepts Back before ChatListScreen.
                    BackHandler(enabled = state.activeConvId != null) {
                        vm.closeConversation()
                    }

                    AnimatedVisibility(
                        visible = state.activeConvId != null,
                        enter = slideInHorizontally(
                            animationSpec = tween(durationMillis = 230, easing = FastOutSlowInEasing),
                            initialOffsetX = { fullWidth -> fullWidth / 3 },
                        ) + fadeIn(animationSpec = tween(durationMillis = 160)),
                        exit = slideOutHorizontally(
                            animationSpec = tween(durationMillis = 200, easing = FastOutSlowInEasing),
                            targetOffsetX = { fullWidth -> fullWidth / 3 },
                        ) + fadeOut(animationSpec = tween(durationMillis = 150)),
                    ) {
                        val detailState = if (state.activeConvId != null) state else renderedDetailState
                        if (detailState != null) {
                            // Block pointer hit-testing from reaching the underlying tab layer
                            // without consuming events in Main pass, which otherwise cancels
                            // LazyColumn touch-slop detection and taps in Final pass.
                            MistGlassBackdrop(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .pointerInput(Unit) {}
                                    .then(
                                        if (scannerMode != null) {
                                            Modifier.clearAndSetSemantics { invisibleToUser() }
                                        } else {
                                            Modifier
                                        },
                                    ),
                            ) {
                                ChatDetailScreen(
                                    state = detailState,
                                    onBack = { vm.closeConversation() },
                                    onInviteDevices = { showGroupInvite = true },
                                    onDeleteConversation = { deletionTarget = it },
                                    onSendText = { vm.sendText(it) },
                                    onSendFile = { vm.sendPickedFile(it) },
                                    onDownloadFile = vm::downloadFile,
                                    onCancelDownload = vm::cancelDownload,
                                    onOpenLocation = { folder ->
                                        val viewIntent = Intent(Intent.ACTION_VIEW)
                                            .setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR)
                                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                        runCatching { context.startActivity(viewIntent) }.onFailure {
                                            // Some document providers do not offer a directory viewer.
                                            val browse = Intent(Intent.ACTION_OPEN_DOCUMENT)
                                                .addCategory(Intent.CATEGORY_OPENABLE)
                                                .setType("*/*")
                                                .putExtra(DocumentsContract.EXTRA_INITIAL_URI, folder)
                                            runCatching { context.startActivity(browse) }
                                                .onFailure { vm.locationUnavailable() }
                                        }
                                    },
                                    onPushClipboard = { vm.pushClipboardToActiveChat() },
                                    onCopyText = { vm.copyToSystemClipboard(it) },
                                    onSyncKeys = { vm.syncKeysNow() },
                                    onReply = { vm.setReplyTarget(it) },
                                    onReact = { msgId, emoji -> vm.addReaction(msgId, emoji) },
                                    onRecall = { vm.recallMessage(it) },
                                    onDraftChange = { text ->
                                        detailState.activeConvId?.let { id -> vm.updateDraft(id, text) }
                                    },
                                    onForward = { vm.startForwardMessage(it) },
                                    onTogglePin = { conv, pinned -> vm.setConversationPinned(conv.convId, pinned) },
                                    onOpenGroupMembers = { showGroupMembers = true },
                                    onTypingChange = { hasText ->
                                        detailState.activeConvId?.let { id -> vm.notifyTyping(id, hasText) }
                                    },
                                    onLoadOlder = vm::loadOlderMessages,
                                )
                            }
                        }
                    }

                    BackHandler(enabled = scannerMode != null) {
                        scannerMode = null
                    }

                    AnimatedVisibility(
                        visible = scannerMode != null,
                        enter = fadeIn(animationSpec = tween(durationMillis = 160)),
                        exit = fadeOut(animationSpec = tween(durationMillis = 140)),
                    ) {
                        val activeMode = scannerMode ?: ScannerMode.TOTP
                        TotpScannerOverlay(
                            onScannedUri = { raw ->
                                val err = if (activeMode == ScannerMode.PAIRING) {
                                    vm.pairViaScannedQrUri(raw)
                                } else {
                                    vm.previewTotpUri(raw)
                                }
                                if (err == null) {
                                    scannerMode = null
                                }
                                err
                            },
                            onManualEntry = {
                                scannerMode = null
                                showTotpManualAdd = true
                            },
                            onDismiss = { scannerMode = null },
                            title = if (activeMode == ScannerMode.PAIRING) strings.pairQrScanTitle else null,
                            hint = if (activeMode == ScannerMode.PAIRING) strings.pairQrScanHint else null,
                            showManualEntry = activeMode == ScannerMode.TOTP,
                        )
                    }
                }
            }

            // Foreground in-app incoming message banner when viewing another tab or conversation.
            AnimatedVisibility(
                visible = state.inAppAlert != null,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .statusBarsPadding()
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                enter = slideInVertically(
                    animationSpec = tween(durationMillis = 220, easing = FastOutSlowInEasing),
                    initialOffsetY = { -it },
                ) + fadeIn(animationSpec = tween(durationMillis = 150)),
                exit = slideOutVertically(
                    animationSpec = tween(durationMillis = 180, easing = FastOutSlowInEasing),
                    targetOffsetY = { -it },
                ) + fadeOut(animationSpec = tween(durationMillis = 140)),
            ) {
                val alert = state.inAppAlert ?: renderedAlert
                if (alert != null) {
                    GlassCard(
                        modifier = Modifier.fillMaxWidth(),
                        cornerRadius = 18.dp,
                        contentPadding = 12.dp,
                        onClick = {
                            vm.dismissInAppAlert()
                            currentTab = BlinkTab.CHATS
                            vm.openConversation(alert.convId)
                        },
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(34.dp)
                                    .clip(CircleShape)
                                    .background(palette.primaryContainer),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.BellRing,
                                    contentDescription = null,
                                    tint = palette.primary,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = alert.title,
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.SemiBold,
                                        color = palette.onSurface,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f, fill = false),
                                    )
                                    if (alert.unreadCount > 1) {
                                        CountBadge(
                                            count = alert.unreadCount,
                                            containerColor = palette.primary,
                                            contentColor = palette.onPrimary,
                                            size = 18.dp,
                                            fontSize = 10.5.sp,
                                        )
                                    }
                                }
                                Text(
                                    text = alert.preview,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = palette.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            IconButton(
                                onClick = { vm.dismissInAppAlert() },
                                modifier = Modifier.size(28.dp),
                            ) {
                                Icon(
                                    imageVector = BlinkIcons.X,
                                    contentDescription = strings.actionCancel,
                                    tint = palette.onSurfaceVariant,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                    }
                }
            }

            // Snackbar overlay above floating nav bar or detail composer
            val snackbarBottomPadding = when {
                state.activeConvId != null -> 76.dp
                state.activeToolboxTool != null -> 20.dp
                else -> 84.dp
            }
            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = snackbarBottomPadding, start = 16.dp, end = 16.dp),
            )
        }
    }
}
