package dev.blinkim.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import dev.blinkim.android.ui.icons.BlinkIcons
import dev.blinkim.android.ui.i18n.LocalBlinkStrings
import dev.blinkim.android.ui.theme.LocalBlinkPalette

@Composable
internal fun ScannerViewfinderScrim(bracketColor: Color) {
    Canvas(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen),
    ) {
        drawRect(Color.Black.copy(alpha = 0.6f))
        val boxSize = (size.minDimension * 0.68f).coerceAtMost(290.dp.toPx())
        val left = (size.width - boxSize) / 2f
        val top = (size.height - boxSize) / 2f - 28.dp.toPx()
        val radius = 24.dp.toPx()

        drawRoundRect(
            color = Color.Transparent,
            topLeft = Offset(left, top),
            size = androidx.compose.ui.geometry.Size(boxSize, boxSize),
            cornerRadius = CornerRadius(radius, radius),
            blendMode = BlendMode.Clear,
        )
        drawRoundRect(
            color = Color.White.copy(alpha = 0.25f),
            topLeft = Offset(left, top),
            size = androidx.compose.ui.geometry.Size(boxSize, boxSize),
            cornerRadius = CornerRadius(radius, radius),
            style = Stroke(width = 1.dp.toPx()),
        )

        val cornerLen = 28.dp.toPx()
        val stroke = 3.5.dp.toPx()
        drawLine(bracketColor, Offset(left, top + radius), Offset(left, top + radius + cornerLen), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + radius, top), Offset(left + radius + cornerLen, top), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + boxSize - radius, top), Offset(left + boxSize - radius - cornerLen, top), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + boxSize, top + radius), Offset(left + boxSize, top + radius + cornerLen), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left, top + boxSize - radius), Offset(left, top + boxSize - radius - cornerLen), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + radius, top + boxSize), Offset(left + radius + cornerLen, top + boxSize), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + boxSize - radius, top + boxSize), Offset(left + boxSize - radius - cornerLen, top + boxSize), stroke, StrokeCap.Round)
        drawLine(bracketColor, Offset(left + boxSize, top + boxSize - radius), Offset(left + boxSize, top + boxSize - radius - cornerLen), stroke, StrokeCap.Round)
    }
}

@Composable
internal fun ScannerPermissionCard(
    modifier: Modifier = Modifier,
    onGrantPermission: () -> Unit,
) {
    val palette = LocalBlinkPalette.current
    val strings = LocalBlinkStrings.current
    Column(
        modifier = modifier
            .padding(horizontal = 28.dp)
            .widthIn(max = 360.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(palette.surfaceHigh)
            .border(0.75.dp, palette.outlineVariant, RoundedCornerShape(24.dp))
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = BlinkIcons.ScanQrCode,
            contentDescription = null,
            tint = palette.primary,
            modifier = Modifier.size(36.dp),
        )
        Text(
            text = strings.totpScannerPermTitle,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
            color = palette.onSurface,
            textAlign = TextAlign.Center,
        )
        Text(
            text = strings.totpScannerPermDesc,
            style = MaterialTheme.typography.bodyMedium,
            color = palette.onSurfaceVariant,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(4.dp))
        Button(
            onClick = onGrantPermission,
            shape = CircleShape,
            colors = ButtonDefaults.buttonColors(
                containerColor = palette.primary,
                contentColor = palette.onPrimary,
            ),
        ) {
            Text(strings.totpScannerPermGrant)
        }
    }
}

@Composable
internal fun ScannerActionPill(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
) {
    OutlinedButton(
        onClick = onClick,
        shape = CircleShape,
        modifier = Modifier.heightIn(min = 44.dp),
        contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp),
        colors = ButtonDefaults.outlinedButtonColors(
            containerColor = Color.White.copy(alpha = 0.12f),
            contentColor = Color.White,
        ),
        border = BorderStroke(1.dp, Color.White.copy(alpha = 0.28f)),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            modifier = Modifier.size(16.dp),
        )
        Spacer(Modifier.size(6.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            maxLines = 1,
            softWrap = false,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
