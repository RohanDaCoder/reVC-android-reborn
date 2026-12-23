package com.revc.game.ui.components

import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.revc.game.ui.theme.ReVcColors

/**
 * The signature reVC backdrop: a Vice City night sky (deep-to-purple
 * gradient) with a soft sunset glow bleeding up from the bottom horizon.
 * Pure vector drawing -- no bitmaps, no extra APK weight.
 *
 * Apply it to whatever fills the screen: Box(Modifier.fillMaxSize().revcBackground()).
 */
fun Modifier.revcBackground(): Modifier = drawBehind {
    val w = size.width
    val h = size.height

    // Night sky ramp.
    drawRect(ReVcColors.NightSky, size = size)

    // Sunset glow rising from the bottom horizon.
    drawRect(
        Brush.radialGradient(
            colorStops = arrayOf(
                0.0f to Color(0x4DFFB86B), // sunset, 30% alpha
                0.45f to Color(0x26FF4E8E), // pink, 15% alpha
                1.0f to Color(0x002A1445),  // fades into the sky
            ),
            center = Offset(w * 0.5f, h * 1.05f),
            radius = w * 0.62f,
        ),
        size = size,
    )

    // Thin neon horizon line over the glow.
    drawRect(
        color = Color(0x59FF4E8E), // 35% alpha pink
        topLeft = Offset(w * 0.18f, h * 0.88f),
        size = Size(w * 0.64f, 1.5.dp.toPx()),
    )
}
