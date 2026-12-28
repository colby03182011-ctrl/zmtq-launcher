package gg.zmtq.client.features;

import gg.zmtq.client.hud.GameInfo;

public class FpsHud extends TextHud {
    public FpsHud() { super("fps", "FPS", "Frames per second", true, 0.005, 0.01); }
    @Override protected String label() { return "FPS"; }
    @Override protected String value(GameInfo g) { return String.valueOf(g.fps()); }
}
