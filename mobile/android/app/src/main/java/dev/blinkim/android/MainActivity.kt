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

internal enum class BlinkTab {
    CHATS,
    DEVICES,
    TOOLBOX,
    SETTINGS,
}

internal enum class ScannerMode {
    TOTP,
    PAIRING,
}

internal const val PREFS_UI = "blink_ui_prefs"
internal const val KEY_NOTIF_PERMISSION_REQUESTED = "notif_permission_requested"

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
        val toolName = intent.getStringExtra(BlinkNotifications.EXTRA_OPEN_TOOLBOX_TOOL)
        if (toolName != null) {
            intent.removeExtra(BlinkNotifications.EXTRA_OPEN_TOOLBOX_TOOL)
            runCatching { ToolboxTool.valueOf(toolName) }.getOrNull()?.let { viewModel.openToolboxTool(it) }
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

