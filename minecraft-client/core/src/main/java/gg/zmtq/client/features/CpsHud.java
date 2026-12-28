package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.hud.GameInfo;

public class CpsHud extends TextHud {
    public final BoolSetting showRight;
    public CpsHud() {
        super("cps", "CPS", "Clicks per second", true, 0.005, 0.04);
        showRight = add(new BoolSetting("show_right", "Show right clicks", "Show right-click CPS too", false));
    }
    @Override protected String label() { return "CPS"; }
    @Override protected String value(GameInfo g) {
        return showRight.on() ? g.cps(0) + " | " + g.cps(1) : String.valueOf(g.cps(0));
    }
}
