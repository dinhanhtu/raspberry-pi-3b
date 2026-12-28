package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp

/** Height of the dock, mini player and meter strip floating over the screens, measured by the app so content can end above them. */
val LocalStackHeight = compositionLocalOf { 190.dp }

/** The top of the stack is only a fade, so the last card may end a little way into it. */
private val FADE_ZONE = 24.dp

/** Padding for a LazyColumn: below the status bar, above the floating dock. */
@Composable
fun screenPadding(): PaddingValues {
    val top = with(LocalDensity.current) { WindowInsets.statusBars.getTop(this).toDp() }
    return PaddingValues(start = Space.xl, end = Space.xl, top = top + Space.l, bottom = LocalStackHeight.current - FADE_ZONE)
}

/** A scrolling screen with a big tinted title, for screens that are a short stack of cards. */
@Composable
fun ScreenColumn(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding()),
        verticalArrangement = Arrangement.spacedBy(Space.l),
    ) {
        ScreenTitle(title)
        content()
    }
}

@Composable
fun ScreenTitle(title: String, modifier: Modifier = Modifier) {
    Text(title, style = Type.hero, color = Ink.text, modifier = modifier.fillMaxWidth().padding(bottom = Space.xs))
}

/** A small tracked heading above a group of cards, on its own dark pill because it sits straight on the aurora. */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Row(modifier.padding(top = Space.xs)) {
        Text(
            text.uppercase(), style = Type.label, color = Ink.soft(LocalTint.current),
            modifier = Modifier.background(Ink.base.copy(alpha = 0.7f), RoundedCornerShape(50)).padding(horizontal = Space.m, vertical = Space.xs + 1.dp),
        )
    }
}
