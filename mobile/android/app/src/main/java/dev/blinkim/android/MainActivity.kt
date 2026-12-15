package dev.blinkim.android

import android.content.Intent
import android.os.Bundle
import android.provider.DocumentsContract
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ChatBubble
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Devices
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.CircularProgressIndicator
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import dev.blinkim.android.ui.components.FloatingGlassNavBar
import dev.blinkim.android.ui.components.GlassCard
import dev.blinkim.android.ui.components.MistGlassBackdrop
import dev.blinkim.android.ui.components.NavBarItemSpec
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.i18n.blinkStringsFor
import dev.blinkim.android.ui.screens.ChatDetailScreen
import dev.blinkim.android.ui.screens.ChatListScreen
import dev.blinkim.android.ui.screens.ClipboardScreen
import dev.blinkim.android.ui.screens.DeleteConversationDialog
import dev.blinkim.android.ui.screens.DevicesScreen
import dev.blinkim.android.ui.screens.SettingsScreen
import dev.blinkim.android.ui.theme.BlinkTheme
import dev.blinkim.android.ui.theme.LocalBlinkPalette
import kotlinx.coroutines.flow.first
import uniffi.blink_ffi.FfiAppLifecycleState
import uniffi.blink_ffi.FfiConversationSummary

private enum class BlinkTab {
    CHATS,
    DEVICES,
    CLIPBOARD,
    SETTINGS,
}

class MainActivity : ComponentActivity() {
    private val viewModel: BlinkViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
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
    val snackbarHostState = remember { SnackbarHostState() }
    var currentTab by rememberSaveable { mutableStateOf(BlinkTab.CHATS) }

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

    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            when (event) {
                Lifecycle.Event.ON_RESUME -> vm.onAppLifecycle(FfiAppLifecycleState.FOREGROUND)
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

    // Automatically bring user to Devices tab if an incoming SPAKE2 request arrives while not in a chat
    LaunchedEffect(state.incomingPairing) {
        if (state.incomingPairing != null && state.activeConvId == null) {
            currentTab = BlinkTab.DEVICES
        }
    }

    if (state.activeConvId != null) {
        BackHandler { vm.closeConversation() }
    }

    val navItems = remember(strings, state.totalUnreadCount, state.onlinePeerCount) {
        listOf(
            NavBarItemSpec(
                id = BlinkTab.CHATS.name,
                label = strings.navMessages,
                icon = Icons.Rounded.ChatBubble,
                badgeCount = state.totalUnreadCount,
            ),
            NavBarItemSpec(
                id = BlinkTab.DEVICES.name,
                label = strings.navDevices,
                icon = Icons.Rounded.Devices,
                badgeCount = state.onlinePeerCount,
            ),
            NavBarItemSpec(
                id = BlinkTab.CLIPBOARD.name,
                label = strings.navClipboard,
                icon = Icons.Rounded.ContentPaste,
            ),
            NavBarItemSpec(
                id = BlinkTab.SETTINGS.name,
                label = strings.navSettings,
                icon = Icons.Rounded.Settings,
            ),
        )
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
                state.activeConvId != null -> {
                    ChatDetailScreen(
                        state = state,
                        onBack = { vm.closeConversation() },
                        onDeleteConversation = { deletionTarget = it },
                        onSendText = { vm.sendText(it) },
                        onSendFile = { vm.sendPickedFile(it) },
                        onDownloadFile = vm::downloadFile,
                        onOpenLocation = { folder ->
                            val view = Intent(Intent.ACTION_VIEW)
                                .setDataAndType(folder, DocumentsContract.Document.MIME_TYPE_DIR)
                                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                            runCatching { context.startActivity(view) }.onFailure {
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
                        onReply = { vm.setReplyTarget(it) },
                        onReact = { msgId, emoji -> vm.addReaction(msgId, emoji) },
                        onRecall = { vm.recallMessage(it) },
                    )
                }
                else -> {
                    when (currentTab) {
                        BlinkTab.CHATS -> ChatListScreen(
                            state = state,
                            onOpenConversation = { vm.openConversation(it) },
                            onDeleteConversation = { deletionTarget = it },
                            onSearchQueryChange = { vm.updateSearchQuery(it) },
                            onFilterChange = { vm.setChatFilter(it) },
                            onCreateGroup = { title, members -> vm.createGroup(title, members) },
                            onConnectManual = { vm.connectManualAddress(it) },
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
                        )
                        BlinkTab.CLIPBOARD -> ClipboardScreen(
                            state = state,
                            onSearchQueryChange = { vm.updateClipSearchQuery(it) },
                            onFilterChange = { vm.setClipFilter(it) },
                            onToggleAutoSync = { vm.setAutoClipboardSync(it) },
                            onPushClipboard = { vm.pushClipboardToActiveChat() },
                            onCopyText = { vm.copyToSystemClipboard(it) },
                            onForwardToChat = { vm.forwardClipboardToChat(it) },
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
                        )
                    }
                }
            }

            // Floating Frosted Glass Pill Bottom Navigation Bar (matching reference _5)
            if (state.isReady && state.activeConvId == null) {
                FloatingGlassNavBar(
                    items = navItems,
                    selectedId = currentTab.name,
                    onSelect = { id ->
                        currentTab = BlinkTab.valueOf(id)
                    },
                    modifier = Modifier.align(Alignment.BottomCenter),
                )
            }

            // Snackbar overlay above floating nav bar
            SnackbarHost(
                hostState = snackbarHostState,
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = if (state.activeConvId == null) 84.dp else 76.dp, start = 16.dp, end = 16.dp),
            )
        }
    }
}
