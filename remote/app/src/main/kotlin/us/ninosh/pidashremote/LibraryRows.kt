package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

private val DARK = Color(0xFF0A0C0F)

/** A round button: Add is outlined glass, Play is filled, so the one that replaces the queue is the loud one. */
@Composable
private fun LibraryAction(glyph: Glyph, filled: Boolean, onClick: () -> Unit) {
    val tint = LocalTint.current
    Box(
        Modifier.size(40.dp).background(if (filled) Brush.linearGradient(listOf(tint, tint.shiftHue(35f))) else Brush.linearGradient(listOf(tint.copy(alpha = 0.16f), tint.copy(alpha = 0.16f))), CircleShape)
            .pressable(onClick = onClick),
        Alignment.Center,
    ) { GlyphIcon(glyph, if (filled) DARK else Ink.text, size = 20.dp) }
}

/** A folder opens when its row is tapped; a song is added or played with the two buttons, as a folder is. */
@Composable
internal fun LibraryRow(item: LibraryItem, onOpen: () -> Unit, onAdd: () -> Unit, onPlay: () -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val color = if (item.dir) tint else trackColor(item.path)
    Row(
        modifier.fillMaxWidth().heightIn(min = 64.dp).clip(RoundedCornerShape(20.dp)).background(tint.copy(alpha = 0.07f))
            .then(if (item.dir) Modifier.clickable(onClick = onOpen) else Modifier)
            .padding(start = 10.dp, end = 8.dp, top = 8.dp, bottom = 8.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(44.dp).background(color.copy(alpha = 0.18f), RoundedCornerShape(14.dp)), Alignment.Center) {
            GlyphIcon(if (item.dir) Glyph.Folder else Glyph.Note, color.mixed(Color.White, 0.35f), size = 22.dp)
        }
        Column(Modifier.weight(1f)) {
            Text(item.title, style = Type.body, color = Ink.text, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (item.sub.isNotEmpty()) Text(item.sub, style = Type.small, color = Ink.soft(tint), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        LibraryAction(Glyph.Add, false, onAdd)
        LibraryAction(Glyph.Play, true, onPlay)
        if (item.dir) GlyphIcon(Glyph.Chevron, Ink.faint(tint), size = 22.dp)
    }
}

/** Where you are as a trail of chips, the deepest lit and scrolled into view; any one of them is the way back. */
@Composable
internal fun Breadcrumbs(path: String, onOpen: (String) -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val trail = crumbs(path)
    val scroll = rememberScrollState()
    LaunchedEffect(path, scroll.maxValue) { scroll.animateScrollTo(scroll.maxValue) }
    Row(modifier.fillMaxWidth().horizontalScroll(scroll), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        trail.forEachIndexed { i, c ->
            if (i > 0) GlyphIcon(Glyph.Chevron, Ink.faint(tint), size = 18.dp)
            Chip(c.label, i == trail.lastIndex, { onOpen(c.path) })
        }
    }
}

/** A line that says what the last Add or Play did, glass over whatever is behind it. */
@Composable
internal fun LibraryNote(text: String, modifier: Modifier = Modifier) {
    Row(modifier.glass(LocalTint.current, 24.dp).background(Ink.base.copy(alpha = 0.55f)).padding(horizontal = 18.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, style = Type.small, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
