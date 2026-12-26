package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import dev.blinkim.android.KeepAliveHealth
import dev.blinkim.android.inspectKeepAliveHealth
import dev.blinkim.android.openBatteryOptimizationSettings
import dev.blinkim.android.openNotificationSettings
import dev.blinkim.android.openRomAutoStartSettings
import dev.blinkim.android.ui.components.GlassDialog
import dev.blinkim.android.ui.components.GlassDialogSection
import dev.blinkim.android.ui.components.StatusBadgePill
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun KeepAliveHealthStrip() {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val ka = strings.keepAlive

    var health by remember { mutableStateOf(inspectKeepAliveHealth(context)) }
    var showGuide by remember { mutableStateOf(false) }

    DisposableEffect(lifecycleOwner, context) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                health = inspectKeepAliveHealth(context)
            }
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    Spacer(Modifier.height(10.dp))
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        FlowRow(
            modifier = Modifier.weight(1f).padding(end = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            StatusBadgePill(
                text = if (health.batteryOptimizationExempt) ka.batteryExemptOk else ka.batteryRestricted,
                containerColor = palette.badgeBg(
                    if (health.batteryOptimizationExempt) palette.success else palette.warning,
                ),
                contentColor = if (health.batteryOptimizationExempt) palette.success else palette.warning,
                icon = if (health.batteryOptimizationExempt) BlinkIcons.ShieldCheck else BlinkIcons.CircleAlert,
            )
            StatusBadgePill(
                text = if (health.notificationsEnabled) ka.notifEnabledOk else ka.notifDisabled,
                containerColor = palette.badgeBg(
                    if (health.notificationsEnabled) palette.success else palette.error,
                ),
                contentColor = if (health.notificationsEnabled) palette.success else palette.error,
                icon = if (health.notificationsEnabled) BlinkIcons.Check else BlinkIcons.CircleAlert,
            )
        }
        OutlinedButton(
            onClick = {
                health = inspectKeepAliveHealth(context)
                showGuide = true
            },
            shape = CircleShape,
            border = BorderStroke(0.5.dp, palette.outlineVariant),
            colors = ButtonDefaults.outlinedButtonColors(
                containerColor = palette.controlTrack,
                contentColor = palette.primary,
            ),
            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
            modifier = Modifier.semantics { contentDescription = ka.openGuideButton },
        ) {
            Text(
                text = ka.openGuideButton,
                style = MaterialTheme.typography.labelMedium,
                color = palette.primary,
                maxLines = 1,
            )
        }
    }

    if (showGuide) {
        SettingsKeepAliveDialog(
            health = health,
            onDismiss = { showGuide = false },
            onRequestBatteryExemption = { openBatteryOptimizationSettings(context) },
            onOpenNotifications = { openNotificationSettings(context) },
            onOpenRomAutoStart = { openRomAutoStartSettings(context, health.romBrand) },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SettingsKeepAliveDialog(
    health: KeepAliveHealth,
    onDismiss: () -> Unit,
    onRequestBatteryExemption: () -> Unit,
    onOpenNotifications: () -> Unit,
    onOpenRomAutoStart: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    val ka = strings.keepAlive
    val steps = remember(health.romBrand, ka) { ka.romSteps(health.romBrand) }

    GlassDialog(
        onDismissRequest = onDismiss,
        title = ka.guideTitle,
        subtitle = {
            Text(
                text = ka.guideSubtitle,
                style = MaterialTheme.typography.bodySmall.copy(lineHeight = 18.sp),
                color = palette.onSurfaceVariant,
            )
        },
        showCloseButton = true,
        contentSpacing = 12.dp,
        footer = {
            OutlinedButton(
                onClick = onDismiss,
                shape = CircleShape,
                modifier = Modifier.fillMaxWidth().height(42.dp),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 0.dp),
            ) {
                Text(
                    text = strings.actionClose,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        },
    ) {
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            StatusBadgePill(
                text = if (health.batteryOptimizationExempt) ka.batteryExemptOk else ka.batteryRestricted,
                containerColor = palette.badgeBg(
                    if (health.batteryOptimizationExempt) palette.success else palette.warning,
                ),
                contentColor = if (health.batteryOptimizationExempt) palette.success else palette.warning,
                icon = if (health.batteryOptimizationExempt) BlinkIcons.ShieldCheck else BlinkIcons.CircleAlert,
            )
            StatusBadgePill(
                text = if (health.notificationsEnabled) ka.notifEnabledOk else ka.notifDisabled,
                containerColor = palette.badgeBg(
                    if (health.notificationsEnabled) palette.success else palette.error,
                ),
                contentColor = if (health.notificationsEnabled) palette.success else palette.error,
                icon = if (health.notificationsEnabled) BlinkIcons.Check else BlinkIcons.CircleAlert,
            )
        }

        GlassDialogSection(contentPadding = PaddingValues(12.dp)) {
            Text(
                text = ka.romStepsHeader(health.romBrand.displayName),
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.SemiBold,
                color = palette.primary,
            )
            steps.forEach { step ->
                Text(
                    text = step,
                    style = MaterialTheme.typography.bodySmall.copy(lineHeight = 18.sp),
                    color = palette.onSurface,
                )
            }
        }

        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (!health.batteryOptimizationExempt) {
                Button(
                    onClick = onRequestBatteryExemption,
                    shape = CircleShape,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = palette.primary,
                        contentColor = palette.onPrimary,
                    ),
                    elevation = ButtonDefaults.buttonElevation(0.dp, 0.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(42.dp)
                        .semantics { contentDescription = ka.batteryActionButton },
                ) {
                    Text(
                        text = ka.batteryActionButton,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }

            OutlinedButton(
                onClick = onOpenRomAutoStart,
                shape = CircleShape,
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(42.dp)
                    .semantics { contentDescription = ka.romAutoStartButton },
            ) {
                Text(
                    text = ka.romAutoStartButton,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            OutlinedButton(
                onClick = onOpenNotifications,
                shape = CircleShape,
                border = BorderStroke(0.5.dp, palette.outlineVariant),
                colors = ButtonDefaults.outlinedButtonColors(
                    containerColor = palette.controlTrack,
                    contentColor = palette.onSurface,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(42.dp)
                    .semantics { contentDescription = ka.notifActionButton },
            ) {
                Text(
                    text = ka.notifActionButton,
                    fontSize = 13.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
