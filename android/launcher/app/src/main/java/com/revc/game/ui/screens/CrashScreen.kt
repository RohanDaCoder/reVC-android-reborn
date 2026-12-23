package com.revc.game.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.revc.game.R
import com.revc.game.ui.components.ReVcButton
import com.revc.game.ui.components.ReVcCard
import com.revc.game.ui.theme.ReVcColors
import com.revc.game.ui.theme.ReVcTypography

/**
 * The crash popup: why the game died, where the full log is, and what to do
 * next (copy details / restart / close). The activity behind it (see
 * CrashDialogActivity) runs in its own translucent window over the dead
 * game; this composable just draws the card on that scrim.
 */
object CrashScreen {

    data class Callbacks(
        val onCopy: () -> Unit,
        /** Null hides the button (report mode runs in a healthy process: nothing to restart). */
        val onRestart: (() -> Unit)?,
        val onClose: () -> Unit,
    )

    @Composable
    fun Content(reason: String, logPath: String?, callbacks: Callbacks) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(24.dp),
            contentAlignment = Alignment.Center,
        ) {
            ReVcCard(Modifier.fillMaxWidth()) {
                BasicText(
                    text = stringResource(R.string.crash_title),
                    style = ReVcTypography.Title.copy(color = ReVcColors.Bad),
                )
                Spacer(Modifier.height(14.dp))

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(200.dp)
                        .verticalScroll(rememberScrollState()),
                ) {
                    BasicText(
                        text = reason,
                        style = ReVcTypography.Mono.copy(
                            color = ReVcColors.Text,
                            fontSize = ReVcTypography.Mono.fontSize * 1.05f,
                        ),
                    )
                }
                Spacer(Modifier.height(12.dp))

                logPath?.let { path ->
                    BasicText(
                        text = stringResource(R.string.crash_log_label),
                        style = ReVcTypography.Label.copy(color = ReVcColors.Teal),
                    )
                    Spacer(Modifier.height(4.dp))
                    BasicText(
                        text = path,
                        style = ReVcTypography.Mono.copy(color = ReVcColors.TextDim),
                    )
                    Spacer(Modifier.height(12.dp))
                }

                Row(
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    ReVcButton(
                        text = stringResource(R.string.crash_copy),
                        onClick = callbacks.onCopy,
                        textStyle = ReVcTypography.Button.copy(fontSize = ReVcTypography.Button.fontSize * 0.8f),
                        modifier = Modifier,
                    )
                    callbacks.onRestart?.let { restart ->
                        ReVcButton(
                            text = stringResource(R.string.crash_restart),
                            onClick = restart,
                            emphasized = true,
                            textStyle = ReVcTypography.Button.copy(fontSize = ReVcTypography.Button.fontSize * 0.8f),
                            modifier = Modifier,
                        )
                    }
                }
                Spacer(Modifier.height(14.dp))
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .clickable(onClick = callbacks.onClose)
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText(
                        text = stringResource(R.string.crash_close),
                        style = ReVcTypography.Button.copy(
                            color = ReVcColors.TextDim,
                            fontSize = ReVcTypography.Button.fontSize * 0.8f,
                        ),
                    )
                }
            }
        }
    }
}
