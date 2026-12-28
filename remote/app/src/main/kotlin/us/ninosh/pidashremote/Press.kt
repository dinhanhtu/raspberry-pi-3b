package us.ninosh.pidashremote

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback

/**
 * A tap target that gives under the finger on a spring and ticks the haptic motor, the way every control here should
 * feel. `primary` is for the actions that matter (play, pause, next): a firmer thud and a deeper dip. Wide rows pass a
 * smaller `dip` so they do not visibly shrink.
 */
fun Modifier.pressable(enabled: Boolean = true, primary: Boolean = false, dip: Float = if (primary) 0.88f else 0.93f, onClick: () -> Unit): Modifier = composed {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(
        if (pressed) dip else 1f,
        spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
        label = "press",
    )
    val haptic = LocalHapticFeedback.current
    graphicsLayer { scaleX = scale; scaleY = scale }
        .clickable(source, null, enabled) {
            haptic.performHapticFeedback(if (primary) HapticFeedbackType.LongPress else HapticFeedbackType.TextHandleMove)
            onClick()
        }
}
