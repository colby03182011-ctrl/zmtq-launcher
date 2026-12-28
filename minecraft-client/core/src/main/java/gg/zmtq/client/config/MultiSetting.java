package gg.zmtq.client.config;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** Any subset of a fixed list of options. */
public class MultiSetting extends Setting<Set<String>> {
    public final List<String> options;

    public MultiSetting(String id, String name, String tooltip, Set<String> def, List<String> options) {
        super(id, name, tooltip, Set.copyOf(def));
        this.options = List.copyOf(options);
    }

    public boolean has(String o) { return value.contains(o); }

    public void toggle(String o) {
        if (!options.contains(o)) return;
        Set<String> n = new LinkedHashSet<>(value);
        if (!n.remove(o)) n.add(o);
        set(n);
    }

    @Override protected Set<String> sanitize(Set<String> v) {
        if (v == null) return defaultValue();
        Set<String> n = new LinkedHashSet<>();
        for (String o : options) if (v.contains(o)) n.add(o);
        return Set.copyOf(n);
    }

    @Override public JsonElement toJson() {
        JsonArray a = new JsonArray();
        for (String o : options) if (value.contains(o)) a.add(o);
        return a;
    }

    @Override public void fromJson(JsonElement e) {
        if (e == null || !e.isJsonArray()) return;
        Set<String> n = new LinkedHashSet<>();
        for (JsonElement x : e.getAsJsonArray()) if (x.isJsonPrimitive()) n.add(x.getAsString());
        set(n);
    }
}
