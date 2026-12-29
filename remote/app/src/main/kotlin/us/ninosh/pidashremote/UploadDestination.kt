package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** The folder the next upload goes to: the one chosen, else the one the library shows (at its top, `Uploads`). */
internal fun uploadTarget(chosen: String?, shown: String) = chosen ?: shown.ifEmpty { UPLOAD_FOLDER }

internal fun targetLabel(folder: String) = folder.ifEmpty { "All music" }

/** A folder typed under `base`; it is made by the first song that lands in it. */
internal fun typedFolder(base: String, typed: String) = joinFolder(base, typed.trim().trim('/'))

/** Always says where songs will go, so a batch never lands somewhere unseen, and opens the chooser. */
@Composable
internal fun UploadTo(folder: String, enabled: Boolean, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.s), Alignment.CenterVertically) {
        Text("Upload to", style = Type.small, color = Ink.soft(LocalTint.current))
        Chip(targetLabel(folder), false, { if (enabled) onClick() }, Modifier.weight(1f, fill = false))
    }
}

/** Walks the Pi's folders; a name typed in the box goes under the folder shown and is made by the first upload. */
@Composable
internal fun DestinationDialog(pi: Pi, start: String, onPick: (String) -> Unit, onClose: () -> Unit) {
    val tint = LocalTint.current
    var at by remember { mutableStateOf(start) }
    var name by remember { mutableStateOf("") }
    val view by pi.poll("/native/browse?path=" + Form.encode(at), 30000, LibraryView::parse)
    val target = typedFolder(at, name)
    DialogPane(onClose, tint) {
        Text("Upload to", style = Type.title, color = Ink.text)
        Breadcrumbs(at, { at = it; name = "" })
        Column(Modifier.heightIn(max = 240.dp).verticalScroll(rememberScrollState())) {
            val folders = view?.items?.filter { it.dir }
            when {
                folders == null -> Text("Reading the folder\u2026", style = Type.small, color = Ink.soft(tint))
                folders.isEmpty() -> Text("No folders in here.", style = Type.small, color = Ink.soft(tint))
                else -> folders.forEach { f ->
                    Row(
                        Modifier.fillMaxWidth().heightIn(min = Space.target).pressable(dip = 0.97f) { at = f.path; name = "" },
                        Arrangement.spacedBy(Space.m), Alignment.CenterVertically,
                    ) {
                        GlyphIcon(Glyph.Folder, tint, size = 22.dp)
                        Text(f.title, Modifier.weight(1f), style = Type.body, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        GlyphIcon(Glyph.Chevron, Ink.soft(tint), size = 20.dp)
                    }
                }
            }
        }
        BasicTextField(
            name, { name = it }, singleLine = true,
            textStyle = Type.body.copy(color = Ink.text), cursorBrush = SolidColor(tint),
            decorationBox = { field ->
                if (name.isEmpty()) Text("New folder here (optional)", style = Type.body, color = Ink.soft(tint))
                field()
            },
            modifier = Modifier.fillMaxWidth().background(tint.copy(alpha = 0.14f), RoundedCornerShape(Radii.s)).padding(Space.l),
        )
        Text("Songs go to ${targetLabel(target)}", style = Type.small, color = Ink.soft(tint), maxLines = 2, overflow = TextOverflow.Ellipsis)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m, Alignment.End)) {
            Chip("Cancel", false, onClose, tint = tint)
            Chip("Use this", true, { onPick(target); onClose() }, tint = tint)
        }
    }
}
