package gg.zmtq.client.fabric;

import com.google.gson.GsonBuilder;
import gg.zmtq.client.ZmtqCore;
import gg.zmtq.client.config.KeySetting;
import gg.zmtq.client.event.Events;
import gg.zmtq.client.fabric.ui.ClickGuiScreen;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.perf.Benchmark;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.MinecraftClient;
import net.minecraft.text.Text;
import net.minecraft.util.Identifier;
import org.lwjgl.glfw.GLFW;

/** Fabric entrypoint: wires Minecraft events into {@link ZmtqCore}. */
public final class ZmtqFabric implements ClientModInitializer {
    public static ZmtqCore CORE;
    public static String MC_VERSION = "";
    private static FabricGameInfo info;
    private static final DrawContextDraw DRAW = new DrawContextDraw();

    private final Map<Integer, Boolean> keyWasDown = new HashMap<>();
    private long lastFrame;
    private boolean lmbWas, rmbWas;
    private boolean cinematicBefore;
    private long cpuSampleAt;
    private double cpuPercent = -1;

    @Override
    public void onInitializeClient() {
        MC_VERSION = FabricLoader.getInstance().getModContainer("minecraft")
                .map(m -> m.getMetadata().getVersion().getFriendlyString()).orElse("unknown");
        CORE = new ZmtqCore(FabricLoader.getInstance().getConfigDir(), MC_VERSION);
        CORE.features.setModLoadedCheck(id -> FabricLoader.getInstance().isModLoaded(id));
        CORE.config.load();
        info = new FabricGameInfo(MinecraftClient.getInstance(), CORE);

        ClientTickEvents.END_CLIENT_TICK.register(this::tick);
        ClientLifecycleEvents.CLIENT_STOPPING.register(c -> save());
        ClientPlayConnectionEvents.JOIN.register((h, s, c) -> CORE.bus.post(new Events.WorldJoin(info.serverAddress())));
        ClientPlayConnectionEvents.DISCONNECT.register((h, c) -> CORE.bus.post(new Events.WorldLeave()));

        HudElementRegistry.addLast(Identifier.of("zmtq", "hud"), (ctx, tick) -> {
            MinecraftClient mc = MinecraftClient.getInstance();
            frame(mc);
            DRAW.with(ctx, mc.textRenderer);
            CORE.hud.render(DRAW, info, ctx.getScaledWindowWidth(), ctx.getScaledWindowHeight());
            renderBenchmarkOverlay(mc);
        });
        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, vanilla -> (ctx, tick) -> {
            MinecraftClient mc = MinecraftClient.getInstance();
            if (CORE.crosshair.isEnabled() && mc.options.getPerspective().isFirstPerson() && mc.currentScreen == null) {
                DRAW.with(ctx, mc.textRenderer);
                CORE.crosshair.render(DRAW, ctx.getScaledWindowWidth() / 2, ctx.getScaledWindowHeight() / 2);
            } else {
                vanilla.render(ctx, tick);
            }
        });
        PerfApplier.loadFromGame(MinecraftClient.getInstance());
    }

    public static FabricGameInfo info() { return info; }

    public static void save() {
        try { CORE.config.save(); } catch (Exception e) { System.err.println("[Zmtq] could not save config: " + e); }
    }

    /** Rising-edge key detection straight from GLFW (doesn't consume game input). */
    private boolean pressed(long window, int key) {
        if (key == KeySetting.NONE) return false;
        boolean down = key <= GLFW.GLFW_MOUSE_BUTTON_LAST
                ? GLFW.glfwGetMouseButton(window, key) == GLFW.GLFW_PRESS
                : GLFW.glfwGetKey(window, key) == GLFW.GLFW_PRESS;
        Boolean was = keyWasDown.put(key, down);
        return down && (was == null || !was);
    }

    private void tick(MinecraftClient mc) {
        long window = mc.getWindow().getHandle();
        boolean free = mc.currentScreen == null;

        boolean menu = pressed(window, CORE.theme.menuKey.key());
        if (free && menu) mc.setScreen(new ClickGuiScreen(null));

        for (Feature f : CORE.features.all()) {
            if (pressed(window, f.toggleKey.key()) && free && !f.alwaysOn()) {
                if (!f.isEnabled() && !CORE.features.canEnable(f)) {
                    actionbar(mc, f.name() + " is off: " + String.join(", ", CORE.features.conflicts(f)) + " is installed");
                    continue;
                }
                f.toggle();
                actionbar(mc, f.name() + (f.isEnabled() ? " §aON" : " §cOFF"));
            }
        }
        if (pressed(window, CORE.benchmark.startKey.key()) && free) toggleBenchmark(mc);

        boolean zoomHeld = free && CORE.zoom.isEnabled() && CORE.zoom.key.bound()
                && GLFW.glfwGetKey(window, CORE.zoom.key.key()) == GLFW.GLFW_PRESS;
        if (zoomHeld != CORE.zoom.held()) {
            if (CORE.zoom.cinematic.on()) {
                if (zoomHeld) cinematicBefore = mc.options.smoothCameraEnabled;
                mc.options.smoothCameraEnabled = zoomHeld || cinematicBefore;
            }
            CORE.zoom.setHeld(zoomHeld);
        }
        CORE.bus.post(new Events.ClientTick());
    }

    /** Runs once per rendered frame (from the HUD pass). */
    private void frame(MinecraftClient mc) {
        long now = System.nanoTime();
        long dt = lastFrame == 0 ? 0 : now - lastFrame;
        lastFrame = now;
        if (dt > 0) CORE.bus.post(new Events.Frame(dt));
        CORE.zoom.update(dt / 1e9);

        long window = mc.getWindow().getHandle();
        boolean l = GLFW.glfwGetMouseButton(window, GLFW.GLFW_MOUSE_BUTTON_LEFT) == GLFW.GLFW_PRESS;
        boolean r = GLFW.glfwGetMouseButton(window, GLFW.GLFW_MOUSE_BUTTON_RIGHT) == GLFW.GLFW_PRESS;
        if (mc.currentScreen == null) {
            if (l && !lmbWas) CORE.bus.post(new Events.MouseDown(0, now));
            if (r && !rmbWas) CORE.bus.post(new Events.MouseDown(1, now));
        }
        lmbWas = l;
        rmbWas = r;

        Benchmark b = CORE.benchmark.bench;
        if (b.state() == Benchmark.State.WARMUP || b.state() == Benchmark.State.RECORDING) {
            if (mc.player != null) {
                mc.player.setYaw(b.yaw(now));
                mc.player.setPitch(0);
            }
            if (b.frame(dt, now, usedMb(), cpu(now), meta(mc))) finishBenchmark(mc, b.result());
        }
    }

    private static long usedMb() {
        Runtime rt = Runtime.getRuntime();
        return (rt.totalMemory() - rt.freeMemory()) >> 20;
    }

    /** Process CPU %, sampled 4x per second (the call isn't free). -1 if the JVM can't tell. */
    private double cpu(long now) {
        if (now - cpuSampleAt > 250_000_000L) {
            cpuSampleAt = now;
            var os = ManagementFactory.getOperatingSystemMXBean();
            if (os instanceof com.sun.management.OperatingSystemMXBean sun) {
                double v = sun.getProcessCpuLoad();
                cpuPercent = v < 0 ? -1 : v * 100;
            }
        }
        return cpuPercent;
    }

    private Map<String, String> meta(MinecraftClient mc) {
        Map<String, String> m = new LinkedHashMap<>();
        m.put("minecraft", MC_VERSION);
        m.put("client", ZmtqCore.VERSION);
        m.put("renderDistance", String.valueOf(mc.options.getViewDistance().getValue()));
        m.put("sodium", String.valueOf(FabricLoader.getInstance().isModLoaded("sodium")));
        m.put("mods", String.valueOf(FabricLoader.getInstance().getAllMods().size()));
        m.put("java", System.getProperty("java.version"));
        m.put("maxHeapMb", String.valueOf(Runtime.getRuntime().maxMemory() >> 20));
        m.put("cpuCores", String.valueOf(Runtime.getRuntime().availableProcessors()));
        return m;
    }

    public static void toggleBenchmark(MinecraftClient mc) {
        Benchmark b = CORE.benchmark.bench;
        if (b.state() == Benchmark.State.WARMUP || b.state() == Benchmark.State.RECORDING) {
            b.cancel();
            actionbar(mc, "Benchmark cancelled");
            return;
        }
        if (mc.player == null) return;
        b.start(CORE.benchmark.label.get(), CORE.benchmark.warmup.get(), CORE.benchmark.duration.get(), mc.player.getYaw(), System.nanoTime());
        actionbar(mc, "Benchmark started — don't move the mouse");
    }

    private void finishBenchmark(MinecraftClient mc, Benchmark.Result r) {
        try {
            Path dir = CORE.dir.resolve("benchmarks");
            Files.createDirectories(dir);
            String name = r.label().replaceAll("[^A-Za-z0-9_-]", "_") + "-" + LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss")) + ".json";
            Files.writeString(dir.resolve(name), new GsonBuilder().setPrettyPrinting().create().toJson(r.toJson()));
        } catch (Exception e) {
            System.err.println("[Zmtq] could not save benchmark: " + e);
        }
        if (mc.player != null) {
            mc.player.sendMessage(Text.literal(String.format(
                    "§d[Zmtq] §fBenchmark '%s': §aavg %.0f FPS§f, 1%% low %.0f, 0.1%% low %.0f, σ %.2f ms, %d spikes. Saved to config/zmtq-client/benchmarks.",
                    r.label(), r.avgFps(), r.onePercentLow(), r.pointOnePercentLow(), r.frameTimeStdDevMs(), r.spikes())), false);
        }
    }

    private void renderBenchmarkOverlay(MinecraftClient mc) {
        Benchmark b = CORE.benchmark.bench;
        if (b.state() != Benchmark.State.WARMUP && b.state() != Benchmark.State.RECORDING) return;
        int w = DRAW.ctx().getScaledWindowWidth();
        double p = b.progress(System.nanoTime());
        String s = (b.state() == Benchmark.State.WARMUP ? "Warming up… " : "Benchmarking… ") + Math.round(p * 100) + "%";
        DRAW.roundRect(w / 2 - 80, 30, w / 2 + 80, 50, 4, 0xC00B0D17);
        DRAW.rect(w / 2 - 76, 45, w / 2 - 76 + (int) (152 * p), 47, CORE.theme.accent.argb());
        DRAW.centered(s, w / 2, 34, 0xFFFFFFFF, false);
    }

    public static void actionbar(MinecraftClient mc, String msg) {
        if (mc.player != null) mc.player.sendMessage(Text.literal(msg), true);
    }
}
