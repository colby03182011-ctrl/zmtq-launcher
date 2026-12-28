package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.config.EnumSetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.hud.Draw;
import java.util.List;

/** Replaces the vanilla crosshair with a configurable one. Purely visual. */
public class CrosshairFeature extends Feature {
    public final EnumSetting style;
    public final NumberSetting size, gap, thickness;
    public final ColorSetting color;
    public final BoolSetting outline, dot;

    public CrosshairFeature() {
        super("crosshair", "Custom crosshair", "Your own crosshair shape and colour", Category.VISUAL, false);
        style = add(new EnumSetting("style", "Style", "Crosshair shape", "Cross", List.of("Cross", "Dot", "Circle", "T")));
        size = add(new NumberSetting("size", "Size", "Arm length", 5, 1, 20, 1));
        gap = add(new NumberSetting("gap", "Gap", "Space in the middle", 2, 0, 10, 1));
        thickness = add(new NumberSetting("thickness", "Thickness", "Line thickness", 1, 1, 4, 1));
        color = add(new ColorSetting("color", "Colour", "Crosshair colour", 0xFFFFFFFF));
        outline = add(new BoolSetting("outline", "Outline", "Dark outline for visibility", true));
        dot = add(new BoolSetting("dot", "Centre dot", "Dot in the middle", false));
    }

    private void bar(Draw d, int x1, int y1, int x2, int y2) {
        if (outline.on()) d.rect(x1 - 1, y1 - 1, x2 + 1, y2 + 1, 0xA0000000);
        d.rect(x1, y1, x2, y2, color.argb());
    }

    /** Draw centred on (cx, cy). */
    public void render(Draw d, int cx, int cy) {
        int s = size.i(), g = gap.i(), t = thickness.i(), h = t / 2;
        switch (style.get()) {
            case "Dot" -> bar(d, cx - h - 1, cy - h - 1, cx + t - h + 1, cy + t - h + 1);
            case "Circle" -> {
                int r = Math.max(2, s);
                for (int a = 0; a < 360; a += 10) {
                    int x = cx + (int) Math.round(Math.cos(Math.toRadians(a)) * r);
                    int y = cy + (int) Math.round(Math.sin(Math.toRadians(a)) * r);
                    d.rect(x, y, x + t, y + t, color.argb());
                }
            }
            default -> {
                if (!style.is("T")) bar(d, cx - h, cy - g - s, cx - h + t, cy - g);
                bar(d, cx - h, cy + g + 1, cx - h + t, cy + g + 1 + s);
                bar(d, cx - g - s, cy - h, cx - g, cy - h + t);
                bar(d, cx + g + 1, cy - h, cx + g + 1 + s, cy - h + t);
            }
        }
        if (dot.on() && !style.is("Dot")) bar(d, cx - h, cy - h, cx - h + t, cy - h + t);
    }
}
