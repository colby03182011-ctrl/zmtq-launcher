package gg.zmtq.client;

import static org.junit.jupiter.api.Assertions.*;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import gg.zmtq.client.config.*;
import gg.zmtq.client.event.Events;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.features.*;
import gg.zmtq.client.hud.*;
import gg.zmtq.client.perf.*;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.*;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class CoreTest {
    @TempDir Path tmp;

    /** Records draw calls; text is 6 px per char, 9 px high (like the vanilla font). */
    static class FakeDraw implements Draw {
        final List<String> texts = new ArrayList<>();
        int rects, depth;
        public void rect(int a, int b, int c, int d, int col) { rects++; }
        public void text(String s, int x, int y, int c, boolean sh) { texts.add(s); }
        public int textWidth(String s) { return s.length() * 6; }
        public int fontHeight() { return 9; }
        public void push(float x, float y, float s) { depth++; }
        public void pop() { depth--; }
    }

    static class FakeGame implements GameInfo {
        boolean sprint, forward;
        List<Effect> effects = new ArrayList<>();
        public boolean inWorld() { return true; }
        public int fps() { return 240; }
        public int ping() { return 42; }
        public double x() { return 100.7; }
        public double y() { return 64; }
        public double z() { return -20.2; }
        public float yaw() { return 90; }
        public String facing() { return "West"; }
        public boolean key(Key k) { return k == Key.FORWARD && forward; }
        public boolean sprinting() { return sprint; }
        public boolean sneaking() { return false; }
        public List<ArmorPiece> armor() { return List.of(new ArmorPiece("head", "Diamond Helmet", 100, 363, null)); }
        public Object mainHand() { return null; }
        public List<Effect> effects() { return effects; }
        public String serverAddress() { return "play.example.net"; }
        public int cps(int b) { return b == 0 ? 11 : 3; }
    }

    ZmtqCore core() { return new ZmtqCore(tmp, "1.21.11"); }

    @Test void registryHasUniqueIdsCategoriesAndSearch() {
        ZmtqCore c = core();
        assertTrue(c.features.all().size() >= 18);
        assertEquals(c.features.all().size(), new HashSet<>(c.features.ids()).size());
        assertFalse(c.features.search("zoom").isEmpty());
        assertTrue(c.features.search("CLICKS PER").stream().anyMatch(f -> f.id().equals("cps")));
        for (Feature f : c.features.all()) {
            assertFalse(f.name().isBlank(), f.id());
            assertFalse(f.description().isBlank(), f.id());
            assertNotNull(f.setting("toggle_key"), "every feature gets a keybind");
        }
    }

    @Test void disabledFeaturesReceiveNoEvents() {
        ZmtqCore c = core();
        AtomicInteger calls = new AtomicInteger();
        Feature f = new Feature("probe", "Probe", "test", gg.zmtq.client.feature.Category.UTILITY, false) {
            @Override protected void onEnable() { on(Events.ClientTick.class, e -> calls.incrementAndGet()); }
        };
        c.features.register(f);
        c.bus.post(new Events.ClientTick());
        f.setEnabled(true);
        c.bus.post(new Events.ClientTick());
        f.setEnabled(false);
        c.bus.post(new Events.ClientTick());
        assertEquals(1, calls.get());
        assertEquals(0, c.bus.handlerCount(Events.ClientTick.class));
    }

    @Test void settingsClampAndValidate() {
        NumberSetting n = new NumberSetting("n", "N", "", 5, 0, 10, 0.5);
        n.set(7.3); assertEquals(7.5, n.get());
        n.set(99.0); assertEquals(10.0, n.get());
        n.set(Double.NaN); assertEquals(5.0, n.get());
        EnumSetting e = new EnumSetting("e", "E", "", "A", List.of("A", "B"));
        e.set("Z"); assertEquals("A", e.get());
        e.cycle(1); assertEquals("B", e.get());
        assertEquals(0xFF9B5CFF, ColorSetting.parse("#9B5CFF"));
        assertEquals(0x80112233, ColorSetting.parse("80112233"));
        assertNull(ColorSetting.parse("nope"));
        MultiSetting m = new MultiSetting("m", "M", "", Set.of("a"), List.of("a", "b"));
        m.toggle("b"); m.toggle("zzz"); assertEquals(Set.of("a", "b"), m.get());
        TextSetting t = new TextSetting("t", "T", "", "x", 3); t.set("abcdef"); assertEquals("abc", t.get());
    }

    @Test void configRoundTripsAndSurvivesCorruption() throws Exception {
        ZmtqCore a = core();
        a.config.load();
        a.zoom.factor.set(8.0);
        a.features.get("clock").setEnabled(true);
        a.theme.accent.set(0xFF00FF00);
        a.config.save();

        ZmtqCore b = core();
        b.config.load();
        assertEquals(8.0, b.zoom.factor.get());
        assertTrue(b.features.get("clock").isEnabled());
        assertEquals(0xFF00FF00, b.theme.accent.argb());

        Files.writeString(b.config.file(), "{ this is not json");
        ZmtqCore c = core();
        c.config.load();
        assertEquals(4.0, c.zoom.factor.get(), "falls back to defaults");
        assertTrue(Files.exists(c.config.file().resolveSibling(c.config.file().getFileName() + ".broken")), "bad file kept");
    }

    @Test void configMigratesOldVersions() {
        ZmtqCore c = core();
        JsonObject v0 = JsonParser.parseString("{\"clicks\": {\"enabled\": false, \"settings\": {\"show_right\": true}}}").getAsJsonObject();
        c.config.apply(v0);
        assertFalse(c.features.get("cps").isEnabled());
        assertTrue(((BoolSetting) c.features.get("cps").setting("show_right")).on());
    }

    @Test void configExportImportAndReset() throws Exception {
        ZmtqCore a = core();
        a.config.load();
        a.crosshair.setEnabled(true);
        a.crosshair.size.set(9.0);
        Path out = tmp.resolve("share.json");
        a.config.exportTo(out);
        a.config.resetAll();
        assertFalse(a.crosshair.isEnabled());
        assertEquals(5.0, a.crosshair.size.get());
        a.config.importFrom(out);
        assertTrue(a.crosshair.isEnabled());
        assertEquals(9.0, a.crosshair.size.get());
    }

    @Test void themeCannotBeDisabled() {
        ZmtqCore c = core();
        c.theme.setEnabled(false);
        assertTrue(c.theme.isEnabled());
    }

    @Test void incompatibleModBlocksFeature() {
        ZmtqCore c = core();
        c.features.setModLoadedCheck(id -> id.equals("zoomify"));
        assertEquals(List.of("zoomify"), c.features.conflicts(c.zoom));
        assertFalse(c.features.canEnable(c.zoom));
    }

    @Test void hudLayoutMathAndSnapping() {
        assertEquals(0, HudLayout.toPixel(0, 1920, 100));
        assertEquals(1820, HudLayout.toPixel(1, 1920, 100));
        assertEquals(0.5, HudLayout.toFraction(910, 1920, 100), 1e-9);
        // near the right edge with a 4 px margin -> snaps to it
        assertEquals(1920 - 100 - 4, HudLayout.snapAxis(1812, 100, 1920, 0, 6, 4, List.of()));
        // near another element's end -> sits right after it
        assertEquals(300, HudLayout.snapAxis(297, 50, 1920, 0, 6, 4, List.of(new int[]{200, 100})));
        // far from everything -> unchanged
        assertEquals(700, HudLayout.snapAxis(700, 50, 1920, 0, 6, 4, List.of()));
        // grid
        assertEquals(640, HudLayout.snapAxis(642, 32, 1920, 16, 6, 4, List.of()));
        // never off-screen
        assertEquals(0, HudLayout.snapAxis(-50, 50, 1920, 0, 0, 0, List.of()));
    }

    @Test void hudLayoutExportImport() {
        ZmtqCore a = core();
        a.config.load();
        HudFeature fps = (HudFeature) a.features.get("fps");
        fps.posX.set(0.7); fps.scale.set(2.0);
        JsonObject layout = HudLayout.export(a.features);
        ZmtqCore b = core();
        b.config.load();
        HudLayout.apply(b.features, layout);
        HudFeature fps2 = (HudFeature) b.features.get("fps");
        assertEquals(0.7, fps2.posX.get(), 1e-9);
        assertEquals(2.0, fps2.scale.get(), 1e-9);
        assertThrows(IllegalArgumentException.class, () -> HudLayout.apply(b.features, new JsonObject()));
    }

    @Test void hudRendersEnabledElementsBalanced() {
        ZmtqCore c = core();
        c.config.load();
        FakeDraw d = new FakeDraw();
        FakeGame g = new FakeGame();
        g.sprint = true;
        g.effects.add(new GameInfo.Effect("Speed", 1, 1200, false));
        c.hud.render(d, g, 1920, 1080);
        assertEquals(0, d.depth, "every push has a pop");
        assertTrue(d.texts.contains("240"), d.texts.toString());
        assertTrue(d.texts.contains("11"));
        assertTrue(d.texts.contains("SPRINTING"));
        assertTrue(d.texts.contains("Speed II"));
        assertTrue(d.texts.contains("1:00"));
        assertTrue(d.texts.contains("X 100"));
        assertTrue(d.texts.contains("42 ms"));
        assertTrue(d.texts.contains("263"), "armor durability left");
    }

    @Test void frameStatsMatchDefinitions() {
        FrameStats s = new FrameStats(1000);
        for (int i = 0; i < 990; i++) s.add(5_000_000);   // 200 FPS
        for (int i = 0; i < 10; i++) s.add(50_000_000);   // 10 stutters of 50 ms
        assertEquals(1000.0 / ((990 * 5 + 10 * 50) / 1000.0), s.averageFps(), 1e-6);
        assertEquals(200, s.onePercentLow(), 1e-6, "99th pct is still a 5 ms frame");
        assertEquals(20, s.pointOnePercentLow(), 1e-6, "99.9th pct hits the 50 ms frames");
        assertEquals(10, s.spikes(2.0));
        assertEquals(50, s.maxMs(), 1e-9);
        FrameStats ring = new FrameStats(3);
        for (int i = 1; i <= 5; i++) ring.add(i * 1_000_000L);
        assertArrayEquals(new long[]{3_000_000, 4_000_000, 5_000_000}, ring.snapshot());
    }

    @Test void benchmarkIsRepeatableAndCompares() {
        Benchmark b = new Benchmark();
        long t = 0;
        b.start("vanilla", 1, 2, 10f, t);
        assertEquals(Benchmark.State.WARMUP, b.state());
        assertEquals(10f, b.yaw(t + 500_000_000L));
        while (b.state() != Benchmark.State.DONE) {
            t += 10_000_000; // 100 FPS
            b.frame(10_000_000, t, 2000, -1, Map.of("mc", "1.21.11"));
        }
        Benchmark.Result vanilla = b.result();
        assertEquals(100, vanilla.avgFps(), 1);
        assertTrue(vanilla.frames() >= 199 && vanilla.frames() <= 201);
        assertEquals(-1, vanilla.cpuAvgPercent());
        assertEquals("1.21.11", vanilla.toJson().getAsJsonObject("meta").get("mc").getAsString());

        b.start("zmtq", 0, 2, 0f, 0);
        assertEquals(180f, b.yaw(1_000_000_000L), 0.01, "half-way = half a turn");
        t = 0;
        while (b.state() != Benchmark.State.DONE) { t += 5_000_000; b.frame(5_000_000, t, 1500, 30, Map.of()); }
        Map<String, Double> cmp = Benchmark.compare(vanilla, b.result());
        assertEquals(100, cmp.get("avgFps"), 1);
        assertEquals(25, cmp.get("memPeak"), 0.01);
    }

    @Test void cpsCountsLastSecondOnly() {
        CpsCounter c = new CpsCounter();
        for (int i = 0; i < 12; i++) c.click(i * 50_000_000L);
        assertEquals(12, c.cps(600_000_000L));
        assertEquals(0, c.cps(5_000_000_000L));
    }

    @Test void zoomAndPerformancePresets() {
        ZoomFeature z = new ZoomFeature();
        z.setEnabled(true);
        z.smooth.set(false);
        assertEquals(1.0, z.update(0.016));
        z.setHeld(true);
        assertEquals(0.25, z.update(0.016), 1e-9);
        assertTrue(z.onScroll(1));
        assertTrue(z.update(0.016) < 0.25);
        z.setHeld(false);
        assertFalse(z.onScroll(1));
        assertEquals(1.0, z.update(0.016));

        PerformanceFeature p = new PerformanceFeature();
        p.applyPreset("Low-end PC");
        assertEquals(6, p.renderDistance.i());
        assertEquals("Minimal", p.particles.get());
        assertEquals("Low-end PC", p.preset.get());
    }

    @Test void crosshairAndRoundRectDraw() {
        FakeDraw d = new FakeDraw();
        new CrosshairFeature().render(d, 100, 100);
        assertTrue(d.rects >= 4);
        d.roundRect(0, 0, 10, 10, 50, 0xFFFFFFFF); // radius clamped, no exception
        assertEquals(0xFF808080, Draw.lerpColor(0xFF000000, 0xFFFFFFFF, 0.5f));
    }
}
