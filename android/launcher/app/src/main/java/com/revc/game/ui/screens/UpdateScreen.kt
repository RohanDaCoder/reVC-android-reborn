package com.revc.game.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.revc.game.update.UpdateDownloader
import com.revc.game.update.UpdateManifest
import com.revc.game.ui.components.revcBackground
import com.revc.game.ui.components.ReVcButton
import com.revc.game.ui.components.ReVcCard
import com.revc.game.ui.components.ReVcProgressBar
import com.revc.game.ui.theme.ReVcColors
import com.revc.game.ui.theme.ReVcTypography

/**
 * The dedicated update launcher screen: a separate room for the whole
 * update flow -- check, download with live percentage / speed / size / ETA,
 * sha256 verification, install -- so the main launcher stays a quiet front
 * door. State and callbacks are owned by UpdateActivity.
 */
object UpdateScreen {

    /** What the screen is showing right now. */
    sealed interface Phase {
        data object Checking : Phase
        data class Available(val manifest: UpdateManifest) : Phase
        data object UpToDate : Phase
        data class CheckFailed(val reason: String) : Phase

        data class Downloading(
            val manifest: UpdateManifest,
            val progress: UpdateDownloader.Progress?,
        ) : Phase

        data class Verifying(val manifest: UpdateManifest) : Phase
        data class Ready(val manifest: UpdateManifest) : Phase
        data class Failed(val reason: String) : Phase
    }

    data class Callbacks(
        val onDownload: (UpdateManifest) -> Unit,
        val onCancel: () -> Unit,
        val onInstall: () -> Unit,
        val onRetry: () -> Unit,
        val onClose: () -> Unit,
    )

    @Composable
    fun Content(phase: Phase, callbacks: Callbacks) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .revcBackground()
                .padding(24.dp),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState()),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Spacer(Modifier.height(28.dp))
                BasicText(
                    text = "UPDATE",
                    style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
                )
                Spacer(Modifier.height(18.dp))

                when (phase) {
                    is Phase.Checking -> CheckingContent()
                    is Phase.Available -> AvailableContent(phase.manifest, callbacks)
                    is Phase.UpToDate -> UpToDateContent(callbacks)
                    is Phase.CheckFailed -> FailedContent(phase.reason, callbacks, retry = true)
                    is Phase.Downloading -> DownloadingContent(phase, callbacks)
                    is Phase.Verifying -> VerifyingContent(phase.manifest)
                    is Phase.Ready -> ReadyContent(phase.manifest, callbacks)
                    is Phase.Failed -> FailedContent(phase.reason, callbacks, retry = true)
                }

                Spacer(Modifier.height(24.dp))
            }

            ReVcButton(
                text = "×",
                onClick = callbacks.onClose,
                modifier = Modifier.align(Alignment.TopEnd),
                textStyle = ReVcTypography.Title,
                contentPadding = androidx.compose.foundation.layout.PaddingValues(
                    horizontal = 18.dp, vertical = 6.dp,
                ),
            )
        }
    }

    // --- phases -------------------------------------------------------------------

    @Composable
    private fun CheckingContent() {
        Spacer(Modifier.height(120.dp))
        BasicText(
            text = "Checking for updates…",
            style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
        )
        Spacer(Modifier.height(18.dp))
        ReVcProgressBar(progress = null, modifier = Modifier.padding(horizontal = 40.dp))
    }

    @Composable
    private fun AvailableContent(manifest: UpdateManifest, callbacks: Callbacks) {
        BasicText(
            text = "v${manifest.version}",
            style = ReVcTypography.Statistic.copy(
                brush = ReVcColors.PinkSoftToTeal,
            ),
        )
        manifest.notes?.let { notes ->
            Spacer(Modifier.height(16.dp))
            ReVcCard(Modifier.fillMaxWidth()) {
                BasicText(
                    text = "RELEASE NOTES",
                    style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
                )
                Spacer(Modifier.height(8.dp))
                BasicText(
                    text = notes,
                    style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
                )
            }
        }
        manifest.size?.let { size ->
            Spacer(Modifier.height(10.dp))
            BasicText(
                text = formatBytes(size),
                style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
            )
        }
        Spacer(Modifier.height(28.dp))
        ReVcButton(
            text = "Download",
            onClick = { callbacks.onDownload(manifest) },
            emphasized = true,
            contentPadding = androidx.compose.foundation.layout.PaddingValues(
                horizontal = 44.dp, vertical = 18.dp,
            ),
        )
    }

    @Composable
    private fun UpToDateContent(callbacks: Callbacks) {
        Spacer(Modifier.height(120.dp))
        BasicText(
            text = "reVC is up to date",
            style = ReVcTypography.Title.copy(color = ReVcColors.Text),
        )
        Spacer(Modifier.height(8.dp))
        BasicText(
            text = "You are running the latest release.",
            style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
        )
    }

    @Composable
    private fun DownloadingContent(phase: Phase.Downloading, callbacks: Callbacks) {
        val progress = phase.progress
        val percent = progress?.percent
        BasicText(
            text = "v${phase.manifest.version}",
            style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
        )
        Spacer(Modifier.height(12.dp))

        if (percent != null) {
            BasicText(
                text = "$percent%",
                style = ReVcTypography.Statistic.copy(brush = ReVcColors.PinkSoftToTeal),
            )
        } else {
            BasicText(
                text = "Downloading…",
                style = ReVcTypography.Statistic.copy(brush = ReVcColors.PinkSoftToTeal),
            )
        }
        Spacer(Modifier.height(16.dp))

        ReVcProgressBar(
            progress = percent?.let { it / 100f }
                ?: progress?.let { p -> p.totalBytes?.takeIf { it > 0 }?.let { p.bytesRead.toFloat() / it } },
        )
        Spacer(Modifier.height(12.dp))

        Row(horizontalArrangement = Arrangement.Center) {
            BasicText(
                text = progress?.let { "${formatBytes(it.bytesRead)}" } ?: "",
                style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
            )
            progress?.totalBytes?.let {
                BasicText(
                    text = "  /  ${formatBytes(it)}",
                    style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
                )
            }
        }
        Row(horizontalArrangement = Arrangement.Center) {
            if (progress != null && progress.speedBps > 0) {
                BasicText(
                    text = "${formatBytes(progress.speedBps)}/s",
                    style = ReVcTypography.Mono.copy(color = ReVcColors.Teal),
                )
            }
            val eta = progress?.etaSeconds
            if (eta != null) {
                Spacer(Modifier.width(16.dp))
                BasicText(
                    text = formatEta(eta),
                    style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
                )
            }
        }
        Spacer(Modifier.height(28.dp))
        ReVcButton(text = "Cancel", onClick = callbacks.onCancel)
    }

    @Composable
    private fun VerifyingContent(manifest: UpdateManifest) {
        BasicText(
            text = "v${manifest.version}",
            style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
        )
        Spacer(Modifier.height(90.dp))
        BasicText(
            text = "Verifying download…",
            style = ReVcTypography.Title.copy(color = ReVcColors.Text),
        )
        Spacer(Modifier.height(18.dp))
        ReVcProgressBar(progress = null, modifier = Modifier.padding(horizontal = 40.dp))
    }

    @Composable
    private fun ReadyContent(manifest: UpdateManifest, callbacks: Callbacks) {
        BasicText(
            text = "v${manifest.version}",
            style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
        )
        Spacer(Modifier.height(70.dp))
        BasicText(
            text = "Verified and ready",
            style = ReVcTypography.Title.copy(
                brush = ReVcColors.PinkSoftToTeal,
                textAlign = TextAlign.Center,
            ),
        )
        Spacer(Modifier.height(10.dp))
        BasicText(
            text = "The download matched its published sha256.",
            style = ReVcTypography.Body.copy(color = ReVcColors.TextDim),
        )
        Spacer(Modifier.height(28.dp))
        ReVcButton(
            text = "Install update",
            onClick = callbacks.onInstall,
            emphasized = true,
            contentPadding = androidx.compose.foundation.layout.PaddingValues(
                horizontal = 44.dp, vertical = 18.dp,
            ),
        )
    }

    @Composable
    private fun FailedContent(reason: String, callbacks: Callbacks, retry: Boolean) {
        Spacer(Modifier.height(80.dp))
        BasicText(
            text = "Update failed",
            style = ReVcTypography.Title.copy(color = ReVcColors.Bad),
        )
        Spacer(Modifier.height(10.dp))
        BasicText(
            text = reason,
            style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
        )
        Spacer(Modifier.height(28.dp))
        if (retry) {
            ReVcButton(text = "Retry", onClick = callbacks.onRetry)
        }
    }

    // --- formatting helpers -----------------------------------------------------------

    private fun formatBytes(bytes: Long): String {
        if (bytes < 1024) return "$bytes B"
        val kb = bytes / 1024.0
        if (kb < 1024) return String.format(java.util.Locale.US, "%.1f KB", kb)
        val mb = kb / 1024.0
        if (mb < 1024) return String.format(java.util.Locale.US, "%.1f MB", mb)
        return String.format(java.util.Locale.US, "%.2f GB", mb / 1024.0)
    }

    private fun formatEta(seconds: Long): String {
        val m = seconds / 60
        val s = seconds % 60
        return String.format(java.util.Locale.US, "%d:%02d left", m, s)
    }
}
