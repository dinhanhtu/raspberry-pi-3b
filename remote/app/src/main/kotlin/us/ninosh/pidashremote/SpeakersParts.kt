package us.ninosh.pidashremote

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/** A pane titled with its glyph; the controls inside default to the card's own tint. */
@Composable
internal fun SpeakerCard(tint: Color, title: String, glyph: Glyph, content: @Composable ColumnScope.() -> Unit) {
    GlassCard(tint = tint) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(36.dp).background(tint.copy(alpha = 0.22f), CircleShape).border(1.dp, tint.copy(alpha = 0.5f), CircleShape), Alignment.Center) {
                GlyphIcon(glyph, tint.mixed(Color.White, 0.4f), size = 20.dp)
            }
            Spacer(Modifier.width(Space.m))
            Text(title, style = Type.title, color = Ink.text, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        CompositionLocalProvider(LocalTint provides tint) {
            Column(Modifier.fillMaxWidth().padding(top = Space.l), verticalArrangement = Arrangement.spacedBy(Space.l + Space.xs), content = content)
        }
    }
}

@Composable
internal fun FieldLabel(text: String, modifier: Modifier = Modifier) {
    Text(text, style = Type.small, color = Ink.soft(LocalTint.current), modifier = modifier)
}

@Composable
internal fun Hint(text: String) {
    Text(text, style = Type.number, color = Ink.soft(LocalTint.current))
}

/** A name with its ON/OFF switch; what the person set stays for [Settle.MS] against a late poll. */
@Composable
internal fun SwitchLine(name: String, server: Boolean, send: (Boolean, () -> Unit) -> Unit) {
    val setting = rememberSetting()
    val on = setting.shown(if (server) 1f else 0f) > 0.5f
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Text(name, style = Type.body, color = Ink.text, maxLines = 2, modifier = Modifier.weight(1f))
        PillSwitch(on, { v -> setting.release(if (v) 1f else 0f); send(v) { setting.fail() } })
    }
}

/** A titled slider whose number sits in the pill. */
@Composable
internal fun LevelLine(name: String, glyph: Glyph, server: Int, onSet: (Int) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(Space.xs)) {
        FieldLabel(name)
        PillSlider(server.toFloat(), 100f, "$server%", { onSet(it.roundToInt()) }, glyph = glyph)
    }
}

/** A titled row of chips, one lit; the chip pressed lights at once and holds against a late poll. An id no chip has lights none. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ChoiceBlock(name: String, hint: String, options: List<ToneModel.Choice>, current: String, send: (String, () -> Unit) -> Unit) {
    val setting = rememberSetting()
    val lit = setting.shown(options.indexOfFirst { it.id == current }.toFloat()).roundToInt()
    Column(verticalArrangement = Arrangement.spacedBy(Space.s)) {
        FieldLabel(name)
        if (hint.isNotEmpty()) Hint(hint)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(Space.xs), verticalArrangement = Arrangement.spacedBy(0.dp)) {
            options.forEachIndexed { i, o ->
                Chip(o.label, i == lit, { setting.release(i.toFloat()); send(o.id) { setting.fail() } })
            }
        }
    }
}
