package gg.zmtq.client.features;

import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;

/** Compass strip: N/E/S/W and degrees slide under a centre marker. */
public class DirectionHud extends HudFeature {
    private static final int W = 160;
    public final ColorSetting marker;

    public DirectionHud() {
        super("direction", "Direction", "Compass strip at the top of the screen", false, 0.5, 0.0);
        marker = add(new ColorSetting("marker", "Marker colour", "Centre marker", 0xFF9B5CFF));
    }

    @Override public int[] size(Draw d, GameInfo g) { return new int[]{W, d.fontHeight() + 4}; }

    @Override public void draw(Draw d, GameInfo g) {
        float yaw = ((g.yaw() % 360) + 360 + 180) % 360; // 0 = north
        String[] names = {"N", "NE", "E", "SE", "S", "SW", "W", "NW"};
        float pxPerDeg = 1.4f;
        for (int deg = 0; deg < 360; deg += 15) {
            float diff = ((deg - yaw + 540) % 360) - 180;
            int x = Math.round(W / 2f + diff * pxPerDeg);
            if (x < 4 || x > W - 4) continue;
            if (deg % 45 == 0) d.centered(names[deg / 45], x, 1, textColor.argb(), shadow.on());
            else d.rect(x, 3, x + 1, 6, 0x80FFFFFF);
        }
        d.rect(W / 2, d.fontHeight() + 1, W / 2 + 1, d.fontHeight() + 4, marker.argb());
    }
}
