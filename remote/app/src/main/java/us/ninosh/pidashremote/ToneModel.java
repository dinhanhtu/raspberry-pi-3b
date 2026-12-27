package us.ninosh.pidashremote;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The `tone` of GET /native/audio: the sound profile, the effects, and each output's bass, mid and treble. */
final class ToneModel {
    static final class Choice {
        final String id;
        final String label;

        Choice(JSONObject o) {
            id = Json.str(o, "id");
            label = Json.str(o, "label");
        }
    }

    static final class Effect {
        final String key;
        final String label;
        final String hint;
        final String current;
        final List<Choice> options = new ArrayList<>();

        Effect(JSONObject o) {
            key = Json.str(o, "key");
            label = Json.str(o, "label");
            hint = Json.str(o, "hint");
            current = Json.str(o, "current");
            for (JSONObject c : Json.objects(o, "options")) options.add(new Choice(c));
        }
    }

    /** False when the Pi has no equaliser plugin: the web page then draws none of this, and neither does the app. */
    final boolean installed;
    /** Empty while a reverb or enhancer stands in for the profile. */
    final String profile;
    final List<Choice> profiles = new ArrayList<>();
    final List<Effect> effects = new ArrayList<>();
    /** The Pi's own limit in dB either way; the app never offers a step it would refuse. */
    final int maxTrim;
    private final Map<String, int[]> trims = new HashMap<>();

    ToneModel(JSONObject t) {
        installed = t != null && t.optBoolean("installed");
        if (!installed) {
            profile = "";
            maxTrim = 0;
            return;
        }
        profile = Json.str(t, "profile");
        maxTrim = Json.num(t, "max_trim", 10);
        for (JSONObject o : Json.objects(t, "profiles")) profiles.add(new Choice(o));
        for (JSONObject o : Json.objects(t, "effects")) effects.add(new Effect(o));
        for (JSONObject o : Json.objects(t, "trims")) {
            trims.put(Json.str(o, "key"), new int[] {Json.num(o, "bass", 0), Json.num(o, "mid", 0), Json.num(o, "treble", 0)});
        }
    }

    /** bass, mid, treble in dB for `output` ("card" or a speaker's label), or null when it has none. */
    int[] trim(String output) {
        return trims.get(output);
    }

    /** Whether reverb or enhance is on, which the Pi plays instead of the profile and the tone. */
    boolean replacesProfile() {
        for (Effect e : effects) {
            if ((e.key.equals("reverb") || e.key.equals("enhance")) && !e.current.equals("off")) return true;
        }
        return false;
    }

    /** Equal when it would draw the same rows; the values are bound separately. */
    String signature() {
        StringBuilder s = new StringBuilder().append(installed);
        for (Choice c : profiles) s.append('|').append(c.id);
        for (Effect e : effects) {
            s.append('|').append(e.key);
            for (Choice c : e.options) s.append(',').append(c.id);
        }
        for (String k : new java.util.TreeSet<>(trims.keySet())) s.append('|').append(k);
        return s.append(maxTrim).toString();
    }
}
