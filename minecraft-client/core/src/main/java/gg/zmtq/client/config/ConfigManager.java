package gg.zmtq.client.config;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.feature.FeatureRegistry;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.function.UnaryOperator;

/**
 * Saves every feature's enabled state and settings to one JSON file.
 *
 * <pre>
 * { "version": 2, "features": { "fps": { "enabled": true, "settings": { ... } } } }
 * </pre>
 *
 * Features register their settings by declaring them; nothing else is needed
 * for them to be saved, loaded, reset, imported and exported. Unknown keys are
 * ignored and missing keys keep defaults, so old and new versions coexist.
 */
public final class ConfigManager {
    public static final int VERSION = 2;
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    private final FeatureRegistry registry;
    private final Path file;
    /** migrations.get(n) upgrades a version-n document to n+1. */
    private final List<UnaryOperator<JsonObject>> migrations = new ArrayList<>();

    public ConfigManager(FeatureRegistry registry, Path file) {
        this.registry = registry;
        this.file = file;
        migrations.add(ConfigManager::v0toV1);
        migrations.add(ConfigManager::v1toV2);
    }

    public Path file() { return file; }

    public JsonObject toJson() {
        JsonObject root = new JsonObject();
        root.addProperty("version", VERSION);
        JsonObject feats = new JsonObject();
        for (Feature f : registry.all()) {
            JsonObject o = new JsonObject();
            o.addProperty("enabled", f.isEnabled());
            JsonObject s = new JsonObject();
            for (Setting<?> st : f.settings()) s.add(st.id(), st.toJson());
            o.add("settings", s);
            feats.add(f.id(), o);
        }
        root.add("features", feats);
        return root;
    }

    public void apply(JsonObject root) {
        root = migrate(root);
        JsonObject feats = root.has("features") && root.get("features").isJsonObject() ? root.getAsJsonObject("features") : new JsonObject();
        for (Feature f : registry.all()) {
            JsonElement fe = feats.get(f.id());
            if (fe == null || !fe.isJsonObject()) {
                f.setEnabled(f.enabledByDefault());
                continue;
            }
            JsonObject o = fe.getAsJsonObject();
            JsonObject s = o.has("settings") && o.get("settings").isJsonObject() ? o.getAsJsonObject("settings") : new JsonObject();
            for (Setting<?> st : f.settings()) st.fromJson(s.get(st.id()));
            boolean en = o.has("enabled") && o.get("enabled").isJsonPrimitive() ? o.get("enabled").getAsBoolean() : f.enabledByDefault();
            f.setEnabled(en && registry.canEnable(f));
        }
    }

    JsonObject migrate(JsonObject root) {
        int v = root.has("version") ? root.get("version").getAsInt() : 0;
        while (v < VERSION) {
            root = migrations.get(v).apply(root);
            v++;
            root.addProperty("version", v);
        }
        return root;
    }

    /** v0 stored features at the top level: { "fps": {...} }. */
    private static JsonObject v0toV1(JsonObject old) {
        JsonObject n = new JsonObject();
        JsonObject feats = new JsonObject();
        for (var e : old.entrySet()) if (!e.getKey().equals("version")) feats.add(e.getKey(), e.getValue());
        n.add("features", feats);
        return n;
    }

    /** v1 named the CPS feature "clicks". */
    private static JsonObject v1toV2(JsonObject root) {
        JsonObject feats = root.getAsJsonObject("features");
        if (feats != null && feats.has("clicks") && !feats.has("cps")) feats.add("cps", feats.remove("clicks"));
        return root;
    }

    /** Load from disk. A corrupt file is kept as .broken and defaults are used. */
    public void load() {
        if (!Files.exists(file)) {
            for (Feature f : registry.all()) f.setEnabled(f.enabledByDefault() && registry.canEnable(f));
            return;
        }
        try {
            String text = Files.readString(file, StandardCharsets.UTF_8);
            apply(JsonParser.parseString(text).getAsJsonObject());
        } catch (Exception ex) {
            try {
                Files.copy(file, file.resolveSibling(file.getFileName() + ".broken"), StandardCopyOption.REPLACE_EXISTING);
            } catch (IOException ignored) {}
            for (Feature f : registry.all()) f.resetToDefaults();
        }
    }

    /** Atomic save (temp file + move) so a crash can't leave half a config. */
    public void save() throws IOException {
        Files.createDirectories(file.getParent());
        Path tmp = file.resolveSibling(file.getFileName() + ".tmp");
        Files.writeString(tmp, GSON.toJson(toJson()), StandardCharsets.UTF_8);
        Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
    }

    public void exportTo(Path out) throws IOException {
        Files.writeString(out, GSON.toJson(toJson()), StandardCharsets.UTF_8);
    }

    public void importFrom(Path in) throws IOException {
        apply(JsonParser.parseString(Files.readString(in, StandardCharsets.UTF_8)).getAsJsonObject());
    }

    public void resetAll() {
        for (Feature f : registry.all()) f.resetToDefaults();
    }
}
