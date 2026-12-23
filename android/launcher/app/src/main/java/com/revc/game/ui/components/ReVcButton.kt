package com.revc.game.ui.components

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.text.TextStyle
import com.revc.game.ui.theme.ReVcColors
import com.revc.game.ui.theme.ReVcTypography

/**
 * A reVC button: a neon-gradient outline around translucent night, the
 * pressed state filling softly pink and nudging the scale down -- no ripples
 * (no Material), the game-console feel instead.
 *
 * [text] is expected to be uppercase; it gets the tracked-out button style.
 */
@Composable
fun ReVcButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    emphasized: Boolean = false,
    textStyle: TextStyle = ReVcTypography.Button,
    contentPadding: PaddingValues = PaddingValues(horizontal = 28.dp, vertical = 16.dp),
) {
    val interaction = remember { MutableInteractionSource() }
    val pressed by interaction.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) 0.97f else 1f,
        animationSpec = tween(durationMillis = 90),
        label = "revc-button-scale",
    )

    val shape = RoundedCornerShape(14.dp)
    val stroke: Brush = if (emphasized) {
        ReVcColors.PinkSoftToTeal
    } else {
        Brush.horizontalGradient(listOf(Color(0x66FF4E8E), Color(0x6626C6DA)))
    }
    val fill = if (pressed) Color(0x29FF4E8E) else Color(0x14F5EDFF)

    Box(
        modifier = modifier
            .scale(scale)
            .clip(shape)
            .background(fill, shape)
            .border(1.5.dp, stroke, shape)
            .clickable(
                interactionSource = interaction,
                indication = null,
                enabled = enabled,
                onClick = onClick,
            )
            .padding(contentPadding),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            text = text.uppercase(),
            style = textStyle.copy(color = if (enabled) ReVcColors.Text else ReVcColors.TextDim),
        )
    }
}
