package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation

/** What the app is doing before it has a Pi to show: searching, a message with a button, or asking for the password. */
@Composable
fun Gate(message: String, button: String?, onButton: () -> Unit) {
    val tint = LocalTint.current
    Column(Modifier.fillMaxSize().padding(Space.xxl), Arrangement.Center, Alignment.CenterHorizontally) {
        GlassCard(raised = true) {
            Text("PI REMOTE", style = Type.label, color = Ink.soft(tint))
            Spacer(Modifier.height(Space.m))
            Text(message, style = Type.title, color = Ink.text)
            if (button != null) {
                Spacer(Modifier.height(Space.xl))
                Chip(button, true, onButton)
            }
        }
    }
}

@Composable
fun Login(notice: String, onLogin: (String, String) -> Unit) {
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val tint = LocalTint.current
    val colors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = tint, unfocusedBorderColor = tint.copy(alpha = 0.6f), focusedTextColor = Ink.text,
        unfocusedTextColor = Ink.text, cursorColor = tint, focusedLabelColor = Ink.soft(tint), unfocusedLabelColor = Ink.soft(tint),
    )
    Column(Modifier.fillMaxSize().padding(Space.xxl), Arrangement.Center) {
        GlassCard(raised = true) {
            Text("SIGN IN", style = Type.label, color = Ink.soft(tint))
            Spacer(Modifier.height(Space.s))
            Text(notice, style = Type.body, color = Ink.text)
            Spacer(Modifier.height(Space.xl))
            OutlinedTextField(user, { user = it }, label = { Text("User") }, singleLine = true, colors = colors, modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(Space.m))
            OutlinedTextField(
                password, { password = it }, label = { Text("Password") }, singleLine = true, colors = colors, modifier = Modifier.fillMaxWidth(),
                visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            )
            Spacer(Modifier.height(Space.xl))
            Chip("Sign in", true, { if (user.isNotBlank()) onLogin(user.trim(), password) })
        }
    }
}
