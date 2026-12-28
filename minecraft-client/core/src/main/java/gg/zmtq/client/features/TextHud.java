package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;

/** Base for one-line "LABEL value" elements (FPS, CPS, Ping, Clock...). */
public abstract class TextHud extends HudFeature {
    public final BoolSetting showLabel;
    public final ColorSetting labelColor;

    protected TextHud(String id, String name, String desc, boolean on, double x, double y) {
        super(id, name, desc, on, x, y);
        showLabel = add(new BoolSetting("show_label", "Show label", "Show the name before the value", true).inGroup("Style"));
        labelColor = add(new ColorSetting("label_color", "Label colour", "Colour of the label", 0xFF9B5CFF).inGroup("Style"));
    }

    protected abstract String label();
    protected abstract String value(GameInfo g);

    private String lbl() { return showLabel.on() ? label() + " " : ""; }

    @Override public int[] size(Draw d, GameInfo g) {
        return new int[]{d.textWidth(lbl() + value(g)), d.fontHeight() - 1};
    }

    @Override public void draw(Draw d, GameInfo g) {
        String l = lbl();
        if (!l.isEmpty()) d.text(l, 0, 0, labelColor.argb(), shadow.on());
        text(d, value(g), d.textWidth(l), 0);
    }
}
