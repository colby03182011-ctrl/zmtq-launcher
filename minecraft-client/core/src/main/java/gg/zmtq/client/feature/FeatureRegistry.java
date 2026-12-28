package gg.zmtq.client.feature;

import gg.zmtq.client.event.EventBus;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;

/** Central list of features. Adding a feature = one {@link #register} call. */
public final class FeatureRegistry {
    private final Map<String, Feature> byId = new LinkedHashMap<>();
    private final EventBus bus;
    private Predicate<String> modLoaded = id -> false;

    public FeatureRegistry(EventBus bus) {
        this.bus = bus;
    }

    /** Tell the registry how to ask the loader whether a mod is present. */
    public void setModLoadedCheck(Predicate<String> check) {
        this.modLoaded = check;
    }

    public <F extends Feature> F register(F f) {
        if (byId.containsKey(f.id())) throw new IllegalStateException("duplicate feature id " + f.id());
        f.attach(bus);
        byId.put(f.id(), f);
        return f;
    }

    public Feature get(String id) { return byId.get(id); }

    @SuppressWarnings("unchecked")
    public <F extends Feature> F get(Class<F> type) {
        for (Feature f : byId.values()) if (type.isInstance(f)) return (F) f;
        return null;
    }

    public List<Feature> all() { return Collections.unmodifiableList(new ArrayList<>(byId.values())); }

    public List<Feature> inCategory(Category c) {
        List<Feature> out = new ArrayList<>();
        for (Feature f : byId.values()) if (f.category() == c) out.add(f);
        return out;
    }

    /** Case-insensitive search over name, id and description. */
    public List<Feature> search(String query) {
        String q = query.trim().toLowerCase(Locale.ROOT);
        List<Feature> out = new ArrayList<>();
        for (Feature f : byId.values()) {
            if (q.isEmpty() || f.name().toLowerCase(Locale.ROOT).contains(q) || f.id().contains(q)
                    || f.description().toLowerCase(Locale.ROOT).contains(q)) out.add(f);
        }
        return out;
    }

    /** Installed mods that conflict with this feature, if any. */
    public List<String> conflicts(Feature f) {
        List<String> out = new ArrayList<>();
        for (String m : f.incompatibleMods()) if (modLoaded.test(m)) out.add(m);
        return out;
    }

    public boolean canEnable(Feature f) { return conflicts(f).isEmpty(); }

    public Set<String> ids() { return byId.keySet(); }
}
