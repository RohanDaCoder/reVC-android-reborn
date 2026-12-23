package com.revc.game.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.revc.game.ui.theme.ReVcColors

/**
 * The reVC progress bar (the loading screen's twin): a translucent track
 * with a pink-to-teal gradient fill. Pass progress = null for the
 * indeterminate sweep used while a total is unknown.
 */
@Composable
fun ReVcProgressBar(
    progress: Float?,
    modifier: Modifier = Modifier,
    height: Dp = 10.dp,
) {
    val sweep = rememberInfiniteTransition(label = "revc-progress-sweep")
    val sweepPhase by sweep.animateFloat(
        initialValue = -0.4f,
        targetValue = 1.4f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1400, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "revc-progress-phase",
    )

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(height)
            .clip(androidx.compose.foundation.shape.RoundedCornerShape(50))
            .drawBehind {
                val w = size.width
                val h = size.height
                val corner = CornerRadius(h / 2f, h / 2f)

                // Track.
                drawRoundRect(
                    color = Color(0x2EF5EDFF),
                    cornerRadius = corner,
                    size = size,
                )

                val fraction = progress?.coerceIn(0f, 1f)
                if (fraction != null) {
                    if (fraction > 0f) {
                        val fillW = w * fraction
                        drawRoundRect(
                            brush = Brush.horizontalGradient(
                                listOf(ReVcColors.Pink, ReVcColors.Teal),
                                startX = 0f,
                                endX = w,
                            ),
                            topLeft = Offset.Zero,
                            size = Size(fillW, h),
                            cornerRadius = corner,
                        )
                    }
                } else {
                    // Indeterminate: a gradient segment sweeping across.
                    val segW = w * 0.3f
                    val x = w * sweepPhase
                    val left = (x).coerceIn(0f, w)
                    val right = (x + segW).coerceIn(0f, w)
                    if (right > left) {
                        drawRoundRect(
                            brush = Brush.horizontalGradient(
                                listOf(
                                    Color.Transparent,
                                    ReVcColors.Pink,
                                    ReVcColors.Teal,
                                    Color.Transparent,
                                ),
                                startX = x,
                                endX = x + segW,
                            ),
                            topLeft = Offset(left, 0f),
                            size = Size(right - left, h),
                            cornerRadius = corner,
                        )
                    }
                }
            },
    )
}
