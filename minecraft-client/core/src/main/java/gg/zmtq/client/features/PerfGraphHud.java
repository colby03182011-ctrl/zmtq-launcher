package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;
import gg.zmtq.client.perf.FrameStats;

/**
 * Frame-time graph with average / 1% low / spikes. Bars above 2x the median
 * frame time are drawn red: those are the stutters you feel.
 */
public class PerfGraphHud extends HudFeature {
    private static final int W = 150, H = 40;
    public final BoolSetting showNumbers;
    private final FrameStats stats;
    private long lastCalc;
    private String line1 = "", line2 = "";

    public PerfGraphHud(FrameStats stats) {
        super("perf_graph", "Performance monitor", "Frame-time graph, 1% lows, memory and CPU", false, 0.995, 0.97);
        this.stats = stats;
        showNumbers = add(new BoolSetting("numbers", "Show numbers", "Average, 1% low and stutter count", true));
    }

    private void recalc() {
        long now = System.nanoTime();
        if (now - lastCalc < 500_000_000L) return; // statistics twice a second, not every frame
        lastCalc = now;
        Runtime r = Runtime.getRuntime();
        line1 = String.format("AVG %.0f  1%% %.0f  0.1%% %.0f", stats.averageFps(), stats.onePercentLow(), stats.pointOnePercentLow());
        line2 = String.format("%.1f ms σ%.1f  spikes %d  %d MB", stats.percentileMs(50), stats.frameTimeStdDevMs(), stats.spikes(2.0),
                (r.totalMemory() - r.freeMemory()) >> 20);
    }

    @Override public int[] size(Draw d, GameInfo g) {
        return new int[]{W, H + (showNumbers.on() ? d.fontHeight() * 2 + 2 : 0)};
    }

    @Override public void draw(Draw d, GameInfo g) {
        long[] f = stats.snapshot();
        double median = Math.max(0.1, stats.percentileMs(50));
        double scaleMs = Math.max(median * 3, 20);
        int n = Math.min(W, f.length);
        d.rect(0, H - Math.round((float) (16.67 / scaleMs * H)), W, H - Math.round((float) (16.67 / scaleMs * H)) + 1, 0x40FFFFFF); // 60 FPS line
        for (int i = 0; i < n; i++) {
            double ms = f[f.length - n + i] / 1e6;
            int bh = (int) Math.min(H, Math.max(1, ms / scaleMs * H));
            int col = ms > median * 2 ? 0xFFFF5C7A : ms > median * 1.4 ? 0xFFFFB547 : 0xFF9B5CFF;
            d.rect(W - n + i, H - bh, W - n + i + 1, H, col);
        }
        if (showNumbers.on()) {
            recalc();
            text(d, line1, 0, H + 2);
            text(d, line2, 0, H + 2 + d.fontHeight());
        }
    }
}
