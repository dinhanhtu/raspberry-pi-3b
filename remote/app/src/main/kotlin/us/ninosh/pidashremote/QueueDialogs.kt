package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog

/** A question over the screen, in the same glass as the cards; the base under it keeps the words legible on any aurora. */
@Composable
private fun QueueDialog(title: String, onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Dialog(onDismissRequest = onDismiss) {
        Column(
            Modifier.fillMaxWidth().background(Ink.base, RoundedCornerShape(28.dp)).glass(LocalTint.current).padding(22.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            Text(title, style = Type.title, color = Ink.text)
            content()
        }
    }
}

@Composable
private fun Buttons(yes: String, enabled: Boolean, onYes: () -> Unit, onCancel: () -> Unit) {
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp, Alignment.End)) {
        Chip("Cancel", false, onCancel)
        if (enabled) Chip(yes, true, onYes) else Chip(yes, false, {}, tint = LocalTint.current.copy(alpha = 0.35f))
    }
}

/** "Sure?" before clearing the queue or forgetting a saved one. */
@Composable
internal fun QueueConfirm(question: String, yes: String, onYes: () -> Unit, onDismiss: () -> Unit) {
    QueueDialog(question, onDismiss) { Buttons(yes, true, { onYes(); onDismiss() }, onDismiss) }
}

/** The name a queue is saved under; an empty name is not accepted, as before. */
@Composable
internal fun QueueNameDialog(onSave: (String) -> Unit, onDismiss: () -> Unit) {
    val tint = LocalTint.current
    var name by remember { mutableStateOf("") }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    fun save() { if (name.isNotBlank()) { onSave(name.trim()); onDismiss() } }
    QueueDialog("Save the queue as", onDismiss) {
        BasicTextField(
            name, { name = it }, Modifier.fillMaxWidth().focusRequester(focus).background(tint.copy(alpha = 0.14f), RoundedCornerShape(16.dp)).padding(16.dp),
            singleLine = true, textStyle = Type.body.copy(color = Ink.text), cursorBrush = SolidColor(tint),
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { save() }),
            decorationBox = { field -> Box { if (name.isEmpty()) Text("Name", style = Type.body, color = Ink.faint(tint)); field() } },
        )
        Buttons("Save", name.isNotBlank(), ::save, onDismiss)
    }
}
