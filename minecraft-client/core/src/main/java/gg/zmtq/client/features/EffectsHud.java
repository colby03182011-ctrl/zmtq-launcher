package gg.zmtq.client.features;

import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;

public class EffectsHud extends HudFeature {
    public EffectsHud() { super("effects", "Potion effects", "Active effects with time left", true, 0.995, 0.3); }

    @Override public boolean visible(GameInfo g) { return !g.effects().isEmpty(); }

    @Override public int[] size(Draw d, GameInfo g) {
        int w = 40;
        for (GameInfo.Effect e : g.effects()) w = Math.max(w, d.textWidth(e.name() + e.roman() + "  " + e.time()));
        return new int[]{w, Math.max(1, g.effects().size()) * d.fontHeight() - 1};
    }

    @Override public void draw(Draw d, GameInfo g) {
        int y = 0;
        for (GameInfo.Effect e : g.effects()) {
            text(d, e.name() + e.roman(), 0, y);
            String t = e.time();
            int col = !e.infinite() && e.durationTicks() < 200 ? 0xFFFF5C7A : 0xFFB0B6D0;
            int[] s = size(d, g);
            d.text(t, s[0] - d.textWidth(t), y, col, shadow.on());
            y += d.fontHeight();
        }
    }
}
