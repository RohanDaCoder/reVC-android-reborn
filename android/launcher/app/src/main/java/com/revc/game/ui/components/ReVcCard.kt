package com.revc.game.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.revc.game.ui.theme.ReVcColors

/**
 * A reVC panel: translucent ink on the night sky, hairline stroke, soft
 * corners. The container of every card on the launcher / update / crash
 * screens.
 */
@Composable
fun ReVcCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(16.dp)
    Column(
        modifier = modifier
            .clip(shape)
            .background(ReVcColors.PanelFill, shape)
            .border(1.dp, ReVcColors.PanelStroke, shape)
            .padding(16.dp),
        content = content,
    )
}
