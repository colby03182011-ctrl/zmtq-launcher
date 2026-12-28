package gg.zmtq.client.config;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

/** Slider value clamped to [min, max] and snapped to step. */
public class NumberSetting extends Setting<Double> {
    public final double min, max, step;

    public NumberSetting(String id, String name, String tooltip, double def, double min, double max, double step) {
        super(id, name, tooltip, def);
        if (min > max || step <= 0) throw new IllegalArgumentException(id);
        this.min = min;
        this.max = max;
        this.step = step;
        this.value = sanitize(def);
    }

    public float f() { return value.floatValue(); }
    public int i() { return (int) Math.round(value); }

    @Override protected Double sanitize(Double v) {
        if (v == null || v.isNaN() || v.isInfinite()) return defaultValue();
        double snapped = min + Math.round((v - min) / step) * step;
        snapped = Math.max(min, Math.min(max, snapped));
        return Math.round(snapped * 1e6) / 1e6;
    }

    /** Fraction 0..1 for slider rendering. */
    public double fraction() { return max == min ? 0 : (value - min) / (max - min); }
    public void setFraction(double t) { set(min + Math.max(0, Math.min(1, t)) * (max - min)); }

    @Override public JsonElement toJson() { return new JsonPrimitive(value); }
    @Override public void fromJson(JsonElement e) {
        if (e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isNumber()) set(e.getAsDouble());
    }
}
