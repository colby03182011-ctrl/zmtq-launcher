package gg.zmtq.client.features;

import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;

/** Shows SPRINTING / SNEAKING while active. Display only — it presses nothing. */
public class StatusHud extends HudFeature {
    public StatusHud() { super("status", "Sprint status", "Shows when you are sprinting or sneaking", true, 0.005, 0.97); }

    private String line(GameInfo g) {
        if (g.sneaking()) return "SNEAKING";
        if (g.sprinting()) return "SPRINTING";
        return "";
    }

    @Override public boolean visible(GameInfo g) { return !line(g).isEmpty(); }
    @Override public int[] size(Draw d, GameInfo g) { return new int[]{Math.max(d.textWidth("SPRINTING"), d.textWidth(line(g))), d.fontHeight() - 1}; }
    @Override public void draw(Draw d, GameInfo g) { text(d, line(g), 0, 0); }
}
