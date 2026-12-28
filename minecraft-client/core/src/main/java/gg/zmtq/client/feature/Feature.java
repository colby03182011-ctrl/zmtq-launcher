package gg.zmtq.client.feature;

import gg.zmtq.client.config.KeySetting;
import gg.zmtq.client.config.Setting;
import gg.zmtq.client.event.EventBus;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Set;

/**
 * Base class for every client feature: unique id, name, description, category,
 * enabled state, settings, a toggle keybind and compatibility metadata.
 *
 * Features register event handlers in {@link #onEnable} and they are removed
 * automatically on disable, so turned-off features never run.
 */
public abstract class Feature {
    private final String id;
    private final String name;
    private final String description;
    private final Category category;
    private final boolean enabledByDefault;
    private boolean enabled;
    private final List<Setting<?>> settings = new ArrayList<>();
    private final List<EventBus.Subscription> subscriptions = new ArrayList<>();
    private EventBus bus;
    public final KeySetting toggleKey;

    protected Feature(String id, String name, String description, Category category, boolean enabledByDefault) {
        if (!id.matches("[a-z0-9_]+")) throw new IllegalArgumentException("bad feature id: " + id);
        this.id = id;
        this.name = name;
        this.description = description;
        this.category = category;
        this.enabledByDefault = enabledByDefault;
        this.toggleKey = add(new KeySetting("toggle_key", "Toggle key", "Key that turns this feature on/off", KeySetting.NONE));
    }

    public final String id() { return id; }
    public final String name() { return name; }
    public final String description() { return description; }
    public final Category category() { return category; }
    public final boolean isEnabled() { return enabled; }
    public final boolean enabledByDefault() { return enabledByDefault; }
    public final List<Setting<?>> settings() { return Collections.unmodifiableList(settings); }

    /** Mod ids this feature should not run alongside (the other mod already does the job). */
    public Set<String> incompatibleMods() { return Set.of(); }

    /** Features that can't be turned off from the UI (e.g. the menu itself). */
    public boolean alwaysOn() { return false; }

    protected final <S extends Setting<?>> S add(S s) {
        for (Setting<?> o : settings) if (o.id().equals(s.id())) throw new IllegalStateException(id + " has two settings named " + s.id());
        settings.add(s);
        return s;
    }

    public Setting<?> setting(String id) {
        for (Setting<?> s : settings) if (s.id().equals(id)) return s;
        return null;
    }

    final void attach(EventBus bus) { this.bus = bus; }

    protected final <E> void on(Class<E> type, java.util.function.Consumer<? super E> handler) {
        subscriptions.add(bus.subscribe(type, handler));
    }

    public final void setEnabled(boolean value) {
        if (alwaysOn()) value = true;
        if (value == enabled) return;
        enabled = value;
        if (value) {
            if (bus != null) onEnable();
        } else {
            subscriptions.forEach(EventBus.Subscription::cancel);
            subscriptions.clear();
            onDisable();
        }
    }

    public final void toggle() { setEnabled(!enabled); }

    protected void onEnable() {}
    protected void onDisable() {}

    public void resetToDefaults() {
        for (Setting<?> s : settings) s.reset();
        setEnabled(enabledByDefault);
    }
}
