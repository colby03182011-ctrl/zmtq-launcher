package gg.zmtq.client.config;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

public class TextSetting extends Setting<String> {
    public final int maxLength;

    public TextSetting(String id, String name, String tooltip, String def, int maxLength) {
        super(id, name, tooltip, def);
        this.maxLength = maxLength;
    }

    @Override protected String sanitize(String v) {
        if (v == null) return defaultValue();
        return v.length() > maxLength ? v.substring(0, maxLength) : v;
    }
    @Override public JsonElement toJson() { return new JsonPrimitive(value); }
    @Override public void fromJson(JsonElement e) {
        if (e != null && e.isJsonPrimitive()) set(e.getAsString());
    }
}
