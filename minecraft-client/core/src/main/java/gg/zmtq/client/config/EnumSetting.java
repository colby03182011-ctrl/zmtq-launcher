package gg.zmtq.client.config;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;
import java.util.List;

/** Dropdown: one of a fixed list of choices. */
public class EnumSetting extends Setting<String> {
    public final List<String> choices;

    public EnumSetting(String id, String name, String tooltip, String def, List<String> choices) {
        super(id, name, tooltip, def);
        if (!choices.contains(def)) throw new IllegalArgumentException(id + ": default not in choices");
        this.choices = List.copyOf(choices);
    }

    @Override protected String sanitize(String v) { return choices.contains(v) ? v : defaultValue(); }
    public void cycle(int dir) {
        int i = (choices.indexOf(value) + dir + choices.size()) % choices.size();
        set(choices.get(i));
    }
    public boolean is(String v) { return value.equals(v); }
    @Override public JsonElement toJson() { return new JsonPrimitive(value); }
    @Override public void fromJson(JsonElement e) {
        if (e != null && e.isJsonPrimitive()) set(e.getAsString());
    }
}
