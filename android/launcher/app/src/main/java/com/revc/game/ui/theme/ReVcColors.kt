package com.revc.game.ui.theme

import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color

/**
 * reVC's own design tokens: a Vice City night palette. Deliberately NOT a
 * Material theme -- the app draws its own components (see ui/components) on
 * top of plain Compose ui/foundation.
 */
object ReVcColors {

    // Night sky ramp (backgrounds).
    val NightDeep = Color(0xFF0B0714)
    val NightMid = Color(0xFF1A1030)
    val NightLow = Color(0xFF2A1445)
    val Night = Color(0xFF120C1D)

    // Neon accents.
    val Pink = Color(0xFFFF4E8E)
    val PinkSoft = Color(0xFFFF7AB8)
    val Teal = Color(0xFF26C6DA)
    val TealSoft = Color(0xFF7FDBE8)
    val Sunset = Color(0xFFFFB86B)

    // Status.
    val Ok = Color(0xFF58E675)
    val Bad = Color(0xFFFF5A6E)

    // Text.
    val Text = Color(0xFFF5EDFF)
    val TextDim = Color(0xB3F5EDFF)

    // Panels / strokes (translucent ink on the night sky).
    val PanelFill = Color(0x1EF5EDFF)
    val PanelStroke = Color(0x38F5EDFF)

    // Shared gradients.
    val PinkToTeal = Brush.horizontalGradient(listOf(Pink, Teal))
    val PinkSoftToTeal = Brush.horizontalGradient(listOf(PinkSoft, Teal))
    val NightSky = Brush.verticalGradient(listOf(NightDeep, NightMid, NightLow))
}
