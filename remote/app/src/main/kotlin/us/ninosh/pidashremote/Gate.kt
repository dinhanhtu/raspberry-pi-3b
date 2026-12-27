package us.ninosh.pidashremote

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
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
import androidx.compose.ui.unit.dp

/** What the app is doing before it has a Pi to show: searching, a message with a button, or asking for the password. */
@Composable
fun Gate(message: String, button: String?, onButton: () -> Unit) {
    Column(Modifier.fillMaxSize().padding(36.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        Text("PI REMOTE", style = Type.label, color = Ink.soft(Tint.player))
        Spacer(Modifier.height(14.dp))
        Text(message, style = Type.title, color = Ink.text)
        if (button != null) {
            Spacer(Modifier.height(24.dp))
            Chip(button, true, onButton)
        }
    }
}

@Composable
fun Login(notice: String, onLogin: (String, String) -> Unit) {
    var user by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val tint = Tint.player
    val colors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = tint, unfocusedBorderColor = tint.copy(alpha = 0.45f), focusedTextColor = Ink.text,
        unfocusedTextColor = Ink.text, cursorColor = tint, focusedLabelColor = tint, unfocusedLabelColor = Ink.soft(tint),
    )
    Column(Modifier.fillMaxSize().padding(36.dp), Arrangement.Center) {
        Text("SIGN IN", style = Type.label, color = Ink.soft(tint))
        Spacer(Modifier.height(10.dp))
        Text(notice, style = Type.body, color = Ink.text)
        Spacer(Modifier.height(20.dp))
        OutlinedTextField(user, { user = it }, label = { Text("User") }, singleLine = true, colors = colors)
        Spacer(Modifier.height(12.dp))
        OutlinedTextField(
            password, { password = it }, label = { Text("Password") }, singleLine = true, colors = colors,
            visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        )
        Spacer(Modifier.height(24.dp))
        Chip("Sign in", true, { if (user.isNotBlank()) onLogin(user.trim(), password) })
    }
}
