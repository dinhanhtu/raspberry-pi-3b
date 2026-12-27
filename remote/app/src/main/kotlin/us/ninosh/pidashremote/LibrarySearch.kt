package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp

/** A pill of glass with a lens and a clear button. The search key and the clear button submit at once instead of waiting out the typing pause. */
@Composable
internal fun SearchField(text: String, onText: (String) -> Unit, onSubmit: (String) -> Unit, modifier: Modifier = Modifier) {
    val tint = LocalTint.current
    val focus = LocalFocusManager.current
    Row(
        modifier.fillMaxWidth().glass(tint, 30.dp).height(56.dp).padding(start = 18.dp, end = 8.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        GlyphIcon(Glyph.Search, tint.mixed(Color.White, 0.3f), size = 22.dp)
        BasicTextField(
            text, onText, Modifier.weight(1f), singleLine = true, textStyle = Type.body.copy(color = Ink.text), cursorBrush = SolidColor(tint),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { onSubmit(text); focus.clearFocus() }),
            decorationBox = { field -> Box { if (text.isEmpty()) Text("Search songs", style = Type.body, color = Ink.faint(tint)); field() } },
        )
        if (text.isNotEmpty()) Box(Modifier.size(40.dp).pressable { onSubmit("") }, Alignment.Center) {
            GlyphIcon(Glyph.Close, Ink.soft(tint), size = 18.dp)
        }
    }
}
