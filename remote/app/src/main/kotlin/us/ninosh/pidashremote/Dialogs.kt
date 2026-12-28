package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties

/** A "sure?" waiting for an answer: what to ask, the word on the yes button, and what yes does. */
internal class Question(val message: String, val yes: String, val run: () -> Unit)

/** The pane both dialogs sit on: opaque under the glass, because a dialog window has no aurora behind it. */
@Composable
internal fun DialogPane(onClose: () -> Unit, tint: Color, content: @Composable ColumnScope.() -> Unit) {
    Dialog(onDismissRequest = onClose, properties = DialogProperties(usePlatformDefaultWidth = false)) {
        Column(
            Modifier.padding(horizontal = Space.xxl).fillMaxWidth().background(LocalWada.current.base, RoundedCornerShape(Radii.l)).glass(tint, Radii.l, raised = true, scrim = 0.7f).padding(Space.xl + 2.dp),
            verticalArrangement = Arrangement.spacedBy(Space.l), content = content,
        )
    }
}

/** Asks before anything destructive; nothing is sent unless the yes button is pressed. */
@Composable
internal fun AskDialog(question: Question?, tint: Color = Combos.hot, onClose: () -> Unit) {
    if (question == null) return
    DialogPane(onClose, tint) {
        Text(question.message, style = Type.body, color = Ink.text)
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m, Alignment.End)) {
            Chip("Cancel", false, onClose, tint = tint)
            Chip(question.yes, true, { onClose(); question.run() }, tint = tint)
        }
    }
}

/** The password of a network that wants one; an empty password is not sent. */
@Composable
internal fun PasswordDialog(network: String, onDone: (String) -> Unit, onClose: () -> Unit) {
    val tint = LocalTint.current
    var text by remember { mutableStateOf("") }
    var shown by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    fun submit() { if (text.isNotEmpty()) { onClose(); onDone(text) } }
    LaunchedEffect(Unit) { focus.requestFocus() }
    DialogPane(onClose, tint) {
        Text("Password for $network", style = Type.title, color = Ink.text)
        BasicTextField(
            text, { text = it }, singleLine = true,
            textStyle = Type.body.copy(color = Ink.text), cursorBrush = SolidColor(tint),
            visualTransformation = if (shown) VisualTransformation.None else PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { submit() }),
            modifier = Modifier.fillMaxWidth().focusRequester(focus).background(tint.copy(alpha = 0.14f), RoundedCornerShape(Radii.s)).padding(Space.l),
        )
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(Space.m), Alignment.CenterVertically) {
            Chip(if (shown) "Hide" else "Show", shown, { shown = !shown }, tint = tint)
            Row(Modifier.weight(1f), Arrangement.spacedBy(Space.m, Alignment.End)) {
                Chip("Cancel", false, onClose, tint = tint)
                Chip("Connect", text.isNotEmpty(), { submit() }, tint = tint)
            }
        }
    }
}
