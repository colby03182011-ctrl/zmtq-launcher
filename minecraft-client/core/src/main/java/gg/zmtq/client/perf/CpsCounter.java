package gg.zmtq.client.perf;

/** Clicks in the last second, using a small ring of timestamps (no allocation). */
public final class CpsCounter {
    private final long[] times = new long[64];
    private int head;

    public CpsCounter() { java.util.Arrays.fill(times, Long.MIN_VALUE); }

    public void click(long nanoTime) {
        times[head] = nanoTime;
        head = (head + 1) % times.length;
    }

    public int cps(long now) {
        int n = 0;
        for (long t : times) if (t != Long.MIN_VALUE && now - t <= 1_000_000_000L && now >= t) n++;
        return n;
    }
}
