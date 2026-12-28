package gg.zmtq.client.fabric;

import gg.zmtq.client.features.PerformanceFeature;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.option.GameOptions;
import net.minecraft.particle.ParticlesMode;

/** Moves values between the Performance feature and Minecraft's own video options. */
public final class PerfApplier {
    private PerfApplier() {}

    /** On start-up, show the game's current options (so we never silently change them). */
    public static void loadFromGame(MinecraftClient mc) {
        PerformanceFeature p = ZmtqFabric.CORE.performance;
        GameOptions o = mc.options;
        if (o == null) return;
        p.renderDistance.set((double) o.getViewDistance().getValue());
        p.simulationDistance.set((double) o.getSimulationDistance().getValue());
        p.entityDistance.set(o.getEntityDistanceScaling().getValue());
        p.particles.set(switch (o.getParticles().getValue()) {
            case ALL -> "All";
            case DECREASED -> "Decreased";
            case MINIMAL -> "Minimal";
        });
        p.entityShadows.set(o.getEntityShadows().getValue());
        p.maxFps.set((double) o.getMaxFps().getValue());
        p.vsync.set(o.getEnableVsync().getValue());
    }

    /** Apply the feature's values to the game and save options.txt. Only called from the menu. */
    public static void apply(MinecraftClient mc) {
        PerformanceFeature p = ZmtqFabric.CORE.performance;
        GameOptions o = mc.options;
        o.getViewDistance().setValue(p.renderDistance.i());
        o.getSimulationDistance().setValue(p.simulationDistance.i());
        o.getEntityDistanceScaling().setValue(p.entityDistance.get());
        o.getParticles().setValue(switch (p.particles.get()) {
            case "All" -> ParticlesMode.ALL;
            case "Minimal" -> ParticlesMode.MINIMAL;
            default -> ParticlesMode.DECREASED;
        });
        o.getEntityShadows().setValue(p.entityShadows.on());
        o.getMaxFps().setValue(p.maxFps.i());
        o.getEnableVsync().setValue(p.vsync.on());
        o.write();
    }
}
