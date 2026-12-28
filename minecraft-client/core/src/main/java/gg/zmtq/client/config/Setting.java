package gg.zmtq.client.config;

import com.google.gson.JsonElement;

/** One configurable value with a default, a tooltip and an optional group. */
public abstract class Setting<T> {
    private final String id;
    private final String name;
    private final String tooltip;
    private final T defaultValue;
    protected T value;
    private String group = "";

    protected Setting(String id, String name, String tooltip, T defaultValue) {
        this.id = id;
        this.name = name;
        this.tooltip = tooltip;
        this.defaultValue = defaultValue;
        this.value = defaultValue;
    }

    public String id() { return id; }
    public String name() { return name; }
    public String tooltip() { return tooltip; }
    public T get() { return value; }
    public T defaultValue() { return defaultValue; }
    public String group() { return group; }

    @SuppressWarnings("unchecked")
    public <S extends Setting<T>> S inGroup(String g) {
        this.group = g;
        return (S) this;
    }

    public void set(T v) { this.value = sanitize(v); }
    public void reset() { this.value = defaultValue; }
    public boolean isDefault() { return java.util.Objects.equals(value, defaultValue); }

    /** Clamp or validate a value. Invalid input falls back to the default. */
    protected T sanitize(T v) { return v == null ? defaultValue : v; }

    public abstract JsonElement toJson();

    /** Read a stored value; anything malformed keeps the current value. */
    public abstract void fromJson(JsonElement e);
}
