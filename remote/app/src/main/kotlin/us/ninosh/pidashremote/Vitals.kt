package us.ninosh.pidashremote

import androidx.compose.ui.graphics.Color
import org.json.JSONObject
import java.util.Locale

/** One gauge: how full the ring is, how close it is to trouble (0 fine, 1 bad), and the words in and under it. */
internal class Reading(fraction: Float, val heat: Float, val text: String, val detail: String) {
    val fraction = fraction.coerceIn(0f, 1f)

    companion object {
        val NONE = Reading(0f, 0f, "\u2013", "")
    }
}

/** What the Pi reports about itself, as the four gauges plus the web page's own wording for the rest. */
internal class Vitals(val model: SystemModel, val temperature: Reading, val load: Reading, val memory: Reading, val disk: Reading) {
    companion object {
        /** The Pi 3 has four cores: a one-minute load of 4 means every core is busy. */
        private const val CORES = 4f

        fun parse(v: JSONObject): Vitals {
            val m = SystemModel(v)
            val s = v.optJSONObject("status") ?: JSONObject()
            return Vitals(m, temperature(s), load(s, m), used(s.optJSONObject("memory"), "available", 0.70f, 0.95f), used(s.optJSONObject("disk"), "free", 0.75f, 0.95f))
        }

        private fun temperature(s: JSONObject): Reading {
            if (s.isNull("cpu_temp")) return Reading.NONE
            val t = s.optDouble("cpu_temp").toFloat()
            return Reading(t / 85f, ramp(t, 55f, 80f), String.format(Locale.ROOT, "%.1f\u00b0", t), "CPU")
        }

        private fun load(s: JSONObject, m: SystemModel): Reading {
            val l = s.optJSONArray("load")
            if (l == null || l.length() < 3) return Reading.NONE
            val one = l.optDouble(0).toFloat()
            return Reading(one / CORES, ramp(one / CORES, 0.75f, 1.5f), String.format(Locale.ROOT, "%.2f", one), m.load)
        }

        private fun used(o: JSONObject?, spare: String, from: Float, to: Float): Reading {
            if (o == null || o.optLong("total") == 0L) return Reading.NONE
            val f = (o.optLong("used").toFloat() / o.optLong("total")).coerceIn(0f, 1f)
            return Reading(f, ramp(f, from, to), Math.round(f * 100).toString() + "%", SystemModel.bytes(o.optLong(spare)) + " free")
        }
    }
}

/** 0 up to `from`, 1 from `to` on, a straight line between: how far into the warning zone a reading is. */
internal fun ramp(x: Float, from: Float, to: Float): Float = ((x - from) / (to - from)).coerceIn(0f, 1f)

/** The colour `t` of the way from this one to `hot`, by hue so a blue gauge warms through violet, not through grey. */
internal fun Color.heated(hot: Color, t: Float): Color {
    if (t <= 0f) return this
    val (h0, s0, v0) = toHsv()
    val (h1, s1, v1) = hot.toHsv()
    val turn = (h1 - h0 + 540f) % 360f - 180f
    return hsv(h0 + turn * t, s0 + (s1 - s0) * t, v0 + (v1 - v0) * t)
}

/** The model joins its warnings into one sentence run; each is its own line on screen. */
internal fun warningLines(text: String): List<String> = text.split(Regex("(?<=\\.) ")).filter { it.isNotBlank() }
