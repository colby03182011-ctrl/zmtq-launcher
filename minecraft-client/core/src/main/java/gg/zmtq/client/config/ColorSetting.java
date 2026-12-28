package gg.zmtq.client.config;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

/** ARGB colour, stored as "#AARRGGBB". */
public class ColorSetting extends Setting<Integer> {
    public ColorSetting(String id, String name, String tooltip, int argb) { super(id, name, tooltip, argb); }

    public int argb() { return value; }
    public int alpha() { return value >>> 24; }

    public static String hex(int argb) { return String.format("#%08X", argb); }

    /** Parses #RRGGBB (opaque) or #AARRGGBB; returns null if invalid. */
    public static Integer parse(String s) {
        if (s == null) return null;
        s = s.trim();
        if (s.startsWith("#")) s = s.substring(1);
        try {
            if (s.length() == 6) return 0xFF000000 | Integer.parseInt(s, 16);
            if (s.length() == 8) return (int) Long.parseLong(s, 16);
        } catch (NumberFormatException ignored) {}
        return null;
    }

    public void setAlpha(int a) { set((Math.max(0, Math.min(255, a)) << 24) | (value & 0xFFFFFF)); }

    @Override public JsonElement toJson() { return new JsonPrimitive(hex(value)); }
    @Override public void fromJson(JsonElement e) {
        if (e == null || !e.isJsonPrimitive()) return;
        Integer c = parse(e.getAsString());
        if (c != null) set(c);
    }
}
