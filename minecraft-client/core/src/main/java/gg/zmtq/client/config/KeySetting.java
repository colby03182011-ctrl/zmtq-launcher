package gg.zmtq.client.config;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

/** A GLFW key code; {@link #NONE} = unbound. */
public class KeySetting extends Setting<Integer> {
    public static final int NONE = -1;

    public KeySetting(String id, String name, String tooltip, int key) { super(id, name, tooltip, key); }

    public boolean bound() { return value != NONE; }
    public int key() { return value; }

    @Override public JsonElement toJson() { return new JsonPrimitive(value); }
    @Override public void fromJson(JsonElement e) {
        if (e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isNumber()) set(e.getAsInt());
    }

    /** Readable name for common GLFW codes (the UI uses the game's own names when available). */
    public static String describe(int key) {
        if (key == NONE) return "None";
        if (key >= 65 && key <= 90) return String.valueOf((char) key);
        if (key >= 48 && key <= 57) return String.valueOf((char) key);
        if (key >= 290 && key <= 314) return "F" + (key - 289);
        return switch (key) {
            case 32 -> "Space";
            case 340 -> "L-Shift";
            case 344 -> "R-Shift";
            case 341 -> "L-Ctrl";
            case 345 -> "R-Ctrl";
            case 342 -> "L-Alt";
            case 346 -> "R-Alt";
            case 258 -> "Tab";
            case 280 -> "Caps";
            default -> "Key " + key;
        };
    }
}
