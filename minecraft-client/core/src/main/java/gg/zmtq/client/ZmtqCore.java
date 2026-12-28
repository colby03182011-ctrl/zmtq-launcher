package gg.zmtq.client;

import gg.zmtq.client.config.ConfigManager;
import gg.zmtq.client.event.EventBus;
import gg.zmtq.client.event.Events;
import gg.zmtq.client.feature.FeatureRegistry;
import gg.zmtq.client.features.*;
import gg.zmtq.client.hud.HudRenderer;
import gg.zmtq.client.perf.CpsCounter;
import gg.zmtq.client.perf.FrameStats;
import java.nio.file.Path;

/**
 * Loader-independent heart of the client. The Fabric entrypoint creates one,
 * feeds it events, and draws through it.
 */
public final class ZmtqCore {
    public static final String VERSION = "0.1.0";

    public final EventBus bus = new EventBus();
    public final FeatureRegistry features = new FeatureRegistry(bus);
    public final FrameStats frames = new FrameStats(1200);
    public final CpsCounter leftClicks = new CpsCounter(), rightClicks = new CpsCounter();
    public final HudRenderer hud = new HudRenderer(features);
    public final ConfigManager config;
    public final Path dir;

    public final ThemeFeature theme;
    public final ZoomFeature zoom;
    public final CrosshairFeature crosshair;
    public final PerformanceFeature performance;
    public final BenchmarkFeature benchmark;
    public final SessionHud session;

    /** @param configDir per-profile config dir (each launcher profile has its own) */
    public ZmtqCore(Path configDir, String minecraftVersion) {
        this.dir = configDir.resolve("zmtq-client");
        this.config = new ConfigManager(features, dir.resolve("config-" + minecraftVersion + ".json"));

        theme = features.register(new ThemeFeature());
        features.register(new FpsHud());
        features.register(new CpsHud());
        features.register(new PingHud());
        features.register(new CoordsHud());
        features.register(new DirectionHud());
        features.register(new ArmorHud());
        features.register(new EffectsHud());
        features.register(new KeystrokesHud());
        features.register(new StatusHud());
        features.register(new ClockHud());
        features.register(new MemoryHud());
        session = features.register(new SessionHud());
        features.register(new PerfGraphHud(frames));
        crosshair = features.register(new CrosshairFeature());
        zoom = features.register(new ZoomFeature());
        performance = features.register(new PerformanceFeature());
        benchmark = features.register(new BenchmarkFeature());

        bus.subscribe(Events.Frame.class, e -> frames.add(e.frameNanos()));
        bus.subscribe(Events.MouseDown.class, e -> (e.button() == 0 ? leftClicks : rightClicks).click(e.nanoTime()));
        bus.subscribe(Events.WorldJoin.class, e -> session.reset());
    }
}
