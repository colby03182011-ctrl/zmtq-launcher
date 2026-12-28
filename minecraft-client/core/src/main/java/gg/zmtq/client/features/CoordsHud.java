package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;

public class CoordsHud extends HudFeature {
    public final BoolSetting showFacing, decimals;

    public CoordsHud() {
        super("coords", "Coordinates", "Your X / Y / Z position", true, 0.005, 0.10);
        showFacing = add(new BoolSetting("facing", "Show facing", "Show the direction you face", true));
        decimals = add(new BoolSetting("decimals", "Decimals", "Show one decimal place", false));
    }

    private String fmt(double v) { return decimals.on() ? String.format("%.1f", v) : String.valueOf((int) Math.floor(v)); }

    private String[] lines(GameInfo g) {
        String f = showFacing.on() ? "  " + g.facing() : "";
        return new String[]{"X " + fmt(g.x()), "Y " + fmt(g.y()), "Z " + fmt(g.z()) + f};
    }

    @Override public int[] size(Draw d, GameInfo g) {
        int w = 0;
        for (String l : lines(g)) w = Math.max(w, d.textWidth(l));
        return new int[]{w, d.fontHeight() * 3 - 1};
    }

    @Override public void draw(Draw d, GameInfo g) {
        String[] l = lines(g);
        for (int i = 0; i < l.length; i++) text(d, l[i], 0, i * d.fontHeight());
    }
}
