package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** A folder opens when its row is tapped; a song is added or played with the two buttons, as a folder is. Play is the filled one, as it replaces the queue. */
@Composable
internal fun LibraryRow(item: LibraryItem, onOpen: () -> Unit, onAdd: () -> Unit, onPlay: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val color = if (item.dir) tint else LocalWada.current.pick(item.path)
    Row(
        modifier.fillMaxWidth().heightIn(min = 64.dp).glass(tint, Radii.m)
            .pressable(enabled = item.dir, dip = 0.97f, onClick = onOpen)
            .padding(start = Space.m, end = Space.xs, top = Space.s, bottom = Space.s),
        Arrangement.spacedBy(Space.m), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp).background(color.copy(alpha = 0.22f), RoundedCornerShape(14.dp)), Alignment.Center) {
            GlyphIcon(if (item.dir) Glyph.Folder else Glyph.Note, color.mixed(Color.White, 0.35f), size = 22.dp)
        }
        Column(Modifier.weight(1f)) {
            Text(item.title, style = Type.body, color = Ink.text, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (item.sub.isNotEmpty()) Text(item.sub, style = Type.small, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            RoundButton(Glyph.Add, "Add ${item.title} to the queue", onAdd)
            RoundButton(Glyph.Play, "Play ${item.title} now", onPlay, filled = true)
        }
        if (item.dir) GlyphIcon(Glyph.Chevron, Ink.soft(tint), size = 20.dp)
    }
}

/** Where you are as a trail of chips, the deepest lit and scrolled into view; any one of them is the way back. */
@Composable
internal fun Breadcrumbs(path: String, onOpen: (String) -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val trail = crumbs(path)
    val scroll = rememberScrollState()
    LaunchedEffect(path, scroll.maxValue) { scroll.animateScrollTo(scroll.maxValue) }
    Row(modifier.fillMaxWidth().horizontalScroll(scroll), Arrangement.spacedBy(Space.xs), Alignment.CenterVertically) {
        trail.forEachIndexed { i, c ->
            if (i > 0) GlyphIcon(Glyph.Chevron, Ink.soft(tint), size = 18.dp)
            Chip(c.label, i == trail.lastIndex, { onOpen(c.path) })
        }
    }
}

/** A line that says what the last Add or Play did, glass over whatever is behind it. */
@Composable
internal fun LibraryNote(text: String, modifier: Modifier = Modifier) {
    Row(modifier.glass(LocalTint.current, Radii.bar, raised = true, scrim = 0.88f).padding(horizontal = Space.xl, vertical = Space.m), verticalAlignment = Alignment.CenterVertically) {
        Text(text, style = Type.small, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
