package com.revc.game.ui.theme

import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * reVC type scale: system sans (heavy, tracked out) and monospace for
 * paths/technical text. No custom font files shipped -- keeps the APK lean
 * and the neon look comes from color, weight and letter spacing.
 */
object ReVcTypography {

    /** The big gradient wordmark ("reVC"). */
    val Wordmark = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Black,
        fontSize = 64.sp,
        letterSpacing = 0.01.sp,
    )

    /** Small tracked-out labels under the wordmark / above cards. */
    val Label = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 13.sp,
        letterSpacing = 3.5.sp,
    )

    /** Card and screen titles. */
    val Title = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 18.sp,
        letterSpacing = 0.2.sp,
    )

    /** Big numbers (download percentage). */
    val Statistic = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Black,
        fontSize = 56.sp,
        letterSpacing = 0.sp,
    )

    /** Body copy. */
    val Body = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 15.sp,
        letterSpacing = 0.1.sp,
    )

    /** Buttons: tracked out, always uppercase text expected. */
    val Button = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 16.sp,
        letterSpacing = 3.sp,
    )

    /** Monospace for file paths and version strings. */
    val Mono = TextStyle(
        fontFamily = FontFamily.Monospace,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        letterSpacing = 0.sp,
    )
}
