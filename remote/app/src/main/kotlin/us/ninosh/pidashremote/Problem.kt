package us.ninosh.pidashremote

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** A failed answer as a coloured pill at the top. A refusal clears itself; trouble reaching the Pi stays with a Retry. */
@Composable
internal fun ProblemBanner(pi: Pi, onRetry: () -> Unit, modifier: Modifier = Modifier) {
    val reply = pi.problem
    val sticky = reply?.kind == Reply.Kind.OFFLINE || reply?.kind == Reply.Kind.SERVER
    LaunchedEffect(reply) { if (reply != null && !sticky) { delay(8000); pi.dismiss() } }
    AnimatedVisibility(reply != null, modifier, enter = fadeIn() + slideInVertically { -it }, exit = fadeOut() + slideOutVertically { -it }) {
        Row(Modifier.fillMaxWidth().glass(Combos.hot, Radii.m, raised = true, scrim = 0.8f).padding(horizontal = Space.l, vertical = Space.m), Arrangement.spacedBy(Space.m), Alignment.CenterVertically) {
            GlyphIcon(Glyph.Warning, Combos.hot.mixed(Color.White, 0.3f), size = 22.dp)
            Text(reply?.error.orEmpty(), style = Type.small, color = Ink.text, modifier = Modifier.weight(1f))
            if (sticky) Chip("Retry", false, { pi.dismiss(); onRetry() }, tint = Combos.hot)
        }
    }
}
