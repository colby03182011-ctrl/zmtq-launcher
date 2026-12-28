package gg.zmtq.client.perf;

import com.google.gson.JsonObject;
import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Repeatable FPS benchmark.
 *
 * Stand somewhere, start it, and don't touch the mouse: after a warm-up the
 * camera turns at a constant speed for the whole run, so every run renders
 * the same views in the same order. Compare a run with Zmtq's optimizations
 * against one with them off (or a vanilla profile) at the same spot.
 */
public final class Benchmark {
    public enum State { IDLE, WARMUP, RECORDING, DONE }

    public record Result(String label, double seconds, int frames, double avgFps, double onePercentLow,
                         double pointOnePercentLow, double frameTimeStdDevMs, double worstFrameMs, int spikes,
                         long memAvgMb, long memPeakMb, double cpuAvgPercent, Map<String, String> meta) {

        public JsonObject toJson() {
            JsonObject o = new JsonObject();
            o.addProperty("label", label);
            o.addProperty("seconds", round(seconds));
            o.addProperty("frames", frames);
            o.addProperty("avgFps", round(avgFps));
            o.addProperty("onePercentLowFps", round(onePercentLow));
            o.addProperty("pointOnePercentLowFps", round(pointOnePercentLow));
            o.addProperty("frameTimeStdDevMs", round(frameTimeStdDevMs));
            o.addProperty("worstFrameMs", round(worstFrameMs));
            o.addProperty("spikes", spikes);
            o.addProperty("memAvgMb", memAvgMb);
            o.addProperty("memPeakMb", memPeakMb);
            o.addProperty("cpuAvgPercent", cpuAvgPercent < 0 ? null : round(cpuAvgPercent));
            JsonObject m = new JsonObject();
            meta.forEach(m::addProperty);
            o.add("meta", m);
            return o;
        }

        private static double round(double v) { return Math.round(v * 100) / 100.0; }
    }

    /** Percentage change from a to b for each headline number (positive = b is better). */
    public static Map<String, Double> compare(Result a, Result b) {
        Map<String, Double> m = new LinkedHashMap<>();
        m.put("avgFps", pct(a.avgFps, b.avgFps));
        m.put("onePercentLow", pct(a.onePercentLow, b.onePercentLow));
        m.put("pointOnePercentLow", pct(a.pointOnePercentLow, b.pointOnePercentLow));
        m.put("frameTimeStdDev", -pct(a.frameTimeStdDevMs, b.frameTimeStdDevMs)); // lower is better
        m.put("memPeak", -pct(a.memPeakMb, b.memPeakMb));
        return m;
    }

    private static double pct(double a, double b) { return a == 0 ? 0 : (b - a) / a * 100.0; }

    private State state = State.IDLE;
    private long startNanos, recordStartNanos, warmupNanos, durationNanos;
    private FrameStats stats;
    private long memSum, memPeak, memSamples;
    private double cpuSum;
    private long cpuSamples;
    private String label = "";
    private float startYaw;
    private Result result;

    public State state() { return state; }
    public Result result() { return result; }

    public void start(String label, double warmupSeconds, double durationSeconds, float currentYaw, long now) {
        this.label = label;
        this.warmupNanos = (long) (warmupSeconds * 1e9);
        this.durationNanos = (long) (durationSeconds * 1e9);
        this.startNanos = now;
        this.startYaw = currentYaw;
        // Enough room for 1000 FPS for the whole run.
        this.stats = new FrameStats((int) Math.min(2_000_000, Math.max(1000, durationSeconds * 1000)));
        memSum = memPeak = memSamples = cpuSamples = 0;
        cpuSum = 0;
        result = null;
        state = warmupNanos > 0 ? State.WARMUP : State.RECORDING;
        recordStartNanos = state == State.RECORDING ? now : 0;
    }

    public void cancel() { state = State.IDLE; }

    /** Call every frame. cpuPercent < 0 means unknown. Returns true when the run just finished. */
    public boolean frame(long frameNanos, long now, long memUsedMb, double cpuPercent, Map<String, String> meta) {
        if (state == State.WARMUP && now - startNanos >= warmupNanos) {
            state = State.RECORDING;
            recordStartNanos = now;
            return false;
        }
        if (state != State.RECORDING) return false;
        stats.add(frameNanos);
        memSum += memUsedMb;
        memPeak = Math.max(memPeak, memUsedMb);
        memSamples++;
        if (cpuPercent >= 0) { cpuSum += cpuPercent; cpuSamples++; }
        if (now - recordStartNanos >= durationNanos) {
            result = new Result(label, (now - recordStartNanos) / 1e9, stats.count(), stats.averageFps(),
                    stats.onePercentLow(), stats.pointOnePercentLow(), stats.frameTimeStdDevMs(), stats.maxMs(),
                    stats.spikes(2.0), memSamples == 0 ? 0 : memSum / memSamples, memPeak,
                    cpuSamples == 0 ? -1 : cpuSum / cpuSamples, meta == null ? Map.of() : Map.copyOf(meta));
            state = State.DONE;
            return true;
        }
        return false;
    }

    /** Camera yaw for a constant 360° turn over the recording, so runs are repeatable. */
    public float yaw(long now) {
        if (state == State.WARMUP) return startYaw;
        if (state != State.RECORDING || durationNanos == 0) return startYaw;
        double t = (double) (now - recordStartNanos) / durationNanos;
        return (float) (startYaw + 360.0 * Math.min(1, t));
    }

    public double progress(long now) {
        long total = warmupNanos + durationNanos;
        return total == 0 ? 1 : Math.min(1, (double) (now - startNanos) / total);
    }
}
