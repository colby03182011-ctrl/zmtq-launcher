package gg.zmtq.client.features;

import gg.zmtq.client.hud.GameInfo;

public class MemoryHud extends TextHud {
    public MemoryHud() { super("memory", "Memory", "Java heap in use / maximum", false, 0.995, 0.04); }
    @Override protected String label() { return "MEM"; }
    @Override protected String value(GameInfo g) {
        Runtime r = Runtime.getRuntime();
        long used = (r.totalMemory() - r.freeMemory()) >> 20, max = r.maxMemory() >> 20;
        return used + "/" + max + " MB";
    }
}
