package gg.zmtq.client.features;

import gg.zmtq.client.config.KeySetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.config.TextSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.perf.Benchmark;

public class BenchmarkFeature extends Feature {
    public final NumberSetting warmup, duration;
    public final TextSetting label;
    public final KeySetting startKey;
    public final Benchmark bench = new Benchmark();

    public BenchmarkFeature() {
        super("benchmark", "FPS benchmark", "Repeatable 360° camera run that measures average FPS, 1% and 0.1% lows", Category.PERFORMANCE, true);
        warmup = add(new NumberSetting("warmup", "Warm-up (s)", "Let chunks load before measuring", 5, 0, 30, 1));
        duration = add(new NumberSetting("duration", "Duration (s)", "Length of the measured run", 30, 10, 120, 5));
        label = add(new TextSetting("label", "Run label", "Name saved with the result, e.g. 'zmtq-pvp' or 'vanilla'", "zmtq", 32));
        startKey = add(new KeySetting("start_key", "Start key", "Starts/stops a run", KeySetting.NONE));
    }
}
