package gg.zmtq.client.perf;

import java.util.Arrays;

/**
 * Ring buffer of frame times with the numbers players care about.
 *
 * Definitions (the same ones CapFrameX/PresentMon-style tools use):
 * <ul>
 *   <li>average FPS = frames / total time (not the mean of per-frame FPS)</li>
 *   <li>1% low FPS = 1000 / (99th-percentile frame time in ms)</li>
 *   <li>0.1% low FPS = 1000 / (99.9th-percentile frame time in ms)</li>
 * </ul>
 * Recording a frame is O(1) and allocation-free; statistics sort a copy and
 * are meant to be computed a few times per second, not every frame.
 */
public final class FrameStats {
    private final long[] nanos;
    private int count;
    private int head;

    public FrameStats(int capacity) {
        nanos = new long[capacity];
    }

    public void add(long frameNanos) {
        if (frameNanos <= 0) return;
        nanos[head] = frameNanos;
        head = (head + 1) % nanos.length;
        if (count < nanos.length) count++;
    }

    public int count() { return count; }
    public void clear() { count = 0; head = 0; }

    public long[] snapshot() {
        long[] out = new long[count];
        for (int i = 0; i < count; i++) out[i] = nanos[(head - count + i + nanos.length) % nanos.length];
        return out;
    }

    public double averageFps() {
        if (count == 0) return 0;
        long total = 0;
        for (long n : snapshot()) total += n;
        return count * 1e9 / total;
    }

    /** Frame time (ms) at percentile p in [0, 100], nearest-rank. */
    public double percentileMs(double p) {
        if (count == 0) return 0;
        long[] s = snapshot();
        Arrays.sort(s);
        int rank = (int) Math.ceil(p / 100.0 * s.length) - 1;
        rank = Math.max(0, Math.min(s.length - 1, rank));
        return s[rank] / 1e6;
    }

    public double lowFps(double percent) {
        double ms = percentileMs(100 - percent);
        return ms <= 0 ? 0 : 1000.0 / ms;
    }

    public double onePercentLow() { return lowFps(1); }
    public double pointOnePercentLow() { return lowFps(0.1); }

    /** Standard deviation of frame times in ms: lower = smoother. */
    public double frameTimeStdDevMs() {
        if (count < 2) return 0;
        long[] s = snapshot();
        double mean = 0;
        for (long n : s) mean += n / 1e6;
        mean /= s.length;
        double v = 0;
        for (long n : s) { double d = n / 1e6 - mean; v += d * d; }
        return Math.sqrt(v / (s.length - 1));
    }

    /** Frames that took more than {@code factor} x the median: visible stutters. */
    public int spikes(double factor) {
        if (count == 0) return 0;
        double median = percentileMs(50);
        int n = 0;
        for (long t : snapshot()) if (t / 1e6 > median * factor) n++;
        return n;
    }

    public double maxMs() {
        long m = 0;
        for (long n : snapshot()) m = Math.max(m, n);
        return m / 1e6;
    }
}
