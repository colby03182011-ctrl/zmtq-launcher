package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.EnumSetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;
import java.util.List;
import java.util.Map;

/**
 * In-game performance controls. The heavy lifting is done by the optimization
 * mods the launcher installs (Sodium, Lithium, EntityCulling, ...); this sets
 * the video options that decide how much work they have to do.
 */
public class PerformanceFeature extends Feature {
    public record Values(int renderDistance, int simulationDistance, double entityDistance, String particles,
                         boolean entityShadows, int maxFps, boolean vsync) {}

    public static final Map<String, Values> PRESETS = Map.of(
            "Low-end PC", new Values(6, 5, 0.75, "Minimal", false, 120, false),
            "Balanced", new Values(12, 8, 1.0, "Decreased", true, 260, false),
            "PvP / High FPS", new Values(8, 6, 1.0, "Decreased", false, 260, false),
            "Visual quality", new Values(20, 10, 1.5, "All", true, 260, true));

    public final EnumSetting preset;
    public final NumberSetting renderDistance, simulationDistance, entityDistance, maxFps;
    public final EnumSetting particles;
    public final BoolSetting entityShadows, vsync;

    public PerformanceFeature() {
        super("performance", "Performance", "Render distance, particles and FPS presets", Category.PERFORMANCE, true);
        preset = add(new EnumSetting("preset", "Preset", "Applies a set of video options", "Custom",
                List.of("Custom", "Low-end PC", "Balanced", "PvP / High FPS", "Visual quality")));
        renderDistance = add(new NumberSetting("render_distance", "Render distance", "Chunks drawn around you (biggest FPS factor)", 12, 2, 32, 1).inGroup("World"));
        simulationDistance = add(new NumberSetting("simulation_distance", "Simulation distance", "Chunks that tick around you", 8, 5, 32, 1).inGroup("World"));
        entityDistance = add(new NumberSetting("entity_distance", "Entity distance", "How far entities are drawn", 1.0, 0.5, 5.0, 0.25).inGroup("World"));
        particles = add(new EnumSetting("particles", "Particles", "Fewer particles = steadier FPS in fights", "Decreased", List.of("All", "Decreased", "Minimal")).inGroup("Effects"));
        entityShadows = add(new BoolSetting("entity_shadows", "Entity shadows", "Round shadows under mobs", true).inGroup("Effects"));
        maxFps = add(new NumberSetting("max_fps", "FPS limit", "260 = unlimited", 260, 30, 260, 10).inGroup("Frame rate"));
        vsync = add(new BoolSetting("vsync", "VSync", "Sync to monitor (adds input delay)", false).inGroup("Frame rate"));
    }

    /** Copies a preset into the individual settings. */
    public void applyPreset(String name) {
        Values v = PRESETS.get(name);
        if (v == null) return;
        preset.set(name);
        renderDistance.set((double) v.renderDistance());
        simulationDistance.set((double) v.simulationDistance());
        entityDistance.set(v.entityDistance());
        particles.set(v.particles());
        entityShadows.set(v.entityShadows());
        maxFps.set((double) v.maxFps());
        vsync.set(v.vsync());
    }
}
