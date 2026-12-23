package com.revc.game.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.revc.game.R
import com.revc.game.update.UpdateManifest
import com.revc.game.ui.components.revcBackground
import com.revc.game.ui.components.ReVcButton
import com.revc.game.ui.components.ReVcCard
import com.revc.game.ui.theme.ReVcColors
import com.revc.game.ui.theme.ReVcTypography

/**
 * The start screen: a Vice City night sky, the gradient wordmark, the state
 * of the game folder, and one neon PLAY. Replaces the old Material-cards
 * layout (the "goofy starting screen") with the reVC design system -- no
 * Material anywhere.
 */
object LauncherScreen {

    data class State(
        val versionName: String,
        val gameFilesFound: Boolean?,
        val gameDirPath: String,
        val update: UpdateManifest?,
    )

    data class Callbacks(
        val onPlay: () -> Unit,
        val onUpdate: () -> Unit,
    )

    @Composable
    fun Content(state: State, callbacks: Callbacks) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .revcBackground(),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 24.dp)
                    .verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Spacer(Modifier.height(48.dp))

                // --- wordmark ---
                BasicText(
                    text = stringResource(R.string.launcher_title),
                    style = ReVcTypography.Wordmark.copy(brush = ReVcColors.PinkSoftToTeal),
                )
                Spacer(Modifier.height(6.dp))
                BasicText(
                    text = stringResource(R.string.launcher_subtitle),
                    style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
                )

                Spacer(Modifier.height(32.dp))

                // --- game files card ---
                GameFilesCard(state)

                // --- update card (only when a newer release is out) ---
                state.update?.let { manifest -> UpdateCard(manifest, callbacks) }

                Spacer(Modifier.height(28.dp))

                // --- play ---
                ReVcButton(
                    text = stringResource(R.string.play),
                    onClick = callbacks.onPlay,
                    emphasized = true,
                    modifier = Modifier.fillMaxWidth(),
                    contentPadding = androidx.compose.foundation.layout.PaddingValues(
                        horizontal = 24.dp, vertical = 20.dp,
                    ),
                )

                Spacer(Modifier.height(40.dp))
            }

            // --- footer pinned to the bottom ---
            Column(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 18.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                BasicText(
                    text = stringResource(R.string.launcher_version, state.versionName),
                    style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
                )
                Spacer(Modifier.height(4.dp))
                BasicText(
                    text = stringResource(R.string.credits),
                    style = ReVcTypography.Mono.copy(
                        color = ReVcColors.TextDim.copy(alpha = 0.65f),
                        fontSize = ReVcTypography.Mono.fontSize * 0.9f,
                    ),
                    modifier = Modifier.padding(horizontal = 24.dp),
                )
            }
        }
    }

    // --- game files card ----------------------------------------------------------

    @Composable
    private fun GameFilesCard(state: State) {
        ReVcCard(Modifier.fillMaxWidth()) {
            BasicText(
                text = stringResource(R.string.game_files_label),
                style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
            )
            Spacer(Modifier.height(10.dp))

            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(9.dp)
                        .clip(CircleShape)
                        .background(
                            when (state.gameFilesFound) {
                                true -> ReVcColors.Ok
                                false -> ReVcColors.Bad
                                null -> ReVcColors.Sunset
                            }
                        ),
                )
                Spacer(Modifier.width(10.dp))
                BasicText(
                    text = when (state.gameFilesFound) {
                        true -> stringResource(R.string.game_files_found)
                        false -> stringResource(R.string.game_files_missing)
                        null -> stringResource(R.string.game_files_found)
                    },
                    style = ReVcTypography.Title.copy(
                        color = when (state.gameFilesFound) {
                            false -> ReVcColors.Bad
                            else -> ReVcColors.Text
                        },
                    ),
                )
            }
            Spacer(Modifier.height(8.dp))
            BasicText(
                text = state.gameDirPath,
                style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
            )
            Spacer(Modifier.height(8.dp))
            BasicText(
                text = stringResource(R.string.game_files_hint),
                style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
            )
        }
    }

    // --- update card -----------------------------------------------------------------

    @Composable
    private fun UpdateCard(manifest: UpdateManifest, callbacks: Callbacks) {
        Spacer(Modifier.height(14.dp))
        ReVcCard(Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BasicText(
                    text = stringResource(R.string.update_available, manifest.version),
                    style = ReVcTypography.Title.copy(color = ReVcColors.Pink),
                )
                manifest.size?.let {
                    BasicText(
                        text = formatMegabytes(it),
                        style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
                    )
                }
            }
            manifest.notes?.let { notes ->
                Spacer(Modifier.height(6.dp))
                BasicText(
                    text = notes,
                    style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(Modifier.height(14.dp))
            ReVcButton(
                text = stringResource(R.string.update_download),
                onClick = callbacks.onUpdate,
                textStyle = ReVcTypography.Button.copy(fontSize = ReVcTypography.Button.fontSize * 0.85f),
                contentPadding = androidx.compose.foundation.layout.PaddingValues(
                    horizontal = 22.dp, vertical = 12.dp,
                ),
            )
        }
    }

    private fun formatMegabytes(bytes: Long): String =
        String.format(java.util.Locale.US, "%.1f MB", bytes / (1024.0 * 1024.0))
}
