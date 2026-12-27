package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp

/** Room under a screen's content for the dock, the mini player and the meter strip that float over it. */
private val BOTTOM = 190.dp

/** Padding for a LazyColumn: below the status bar, above the floating dock. */
@Composable
fun screenPadding(): PaddingValues {
    val top = with(LocalDensity.current) { WindowInsets.statusBars.getTop(this).toDp() }
    return PaddingValues(start = 20.dp, end = 20.dp, top = top + 16.dp, bottom = BOTTOM)
}

/** A scrolling screen with a big tinted title, for screens that are a short stack of cards. */
@Composable
fun ScreenColumn(title: String, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(screenPadding()),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        ScreenTitle(title)
        content()
    }
}

@Composable
fun ScreenTitle(title: String, modifier: Modifier = Modifier) {
    Text(title, style = Type.hero, color = Ink.text, modifier = modifier.fillMaxWidth().padding(bottom = 4.dp))
}

/** A small tinted heading above a group of cards. */
@Composable
fun SectionLabel(text: String, modifier: Modifier = Modifier) {
    Text(text.uppercase(), style = Type.label, color = Ink.soft(LocalTint.current), modifier = modifier.padding(start = 4.dp, top = 6.dp))
}
