package gg.zmtq.client.hud;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;

/**
 * A feature with an on-screen element. Position and look are ordinary
 * settings, so they are saved, reset and exported like everything else.
 *
 * New HUD elements only need {@link #size} and {@link #draw}; the editor,
 * snapping, scaling and saving come for free.
 */
public abstract class HudFeature extends Feature {
    public final NumberSetting posX, posY, scale;
    public final BoolSetting background, shadow;
    public final ColorSetting textColor, bgColor;
    public static final int PAD = 4;

    protected HudFeature(String id, String name, String description, boolean enabledByDefault, double x, double y) {
        super(id, name, description, Category.HUD, enabledByDefault);
        posX = add(new NumberSetting("x", "X", "Horizontal position (0 = left, 1 = right)", x, 0, 1, 0.0001).inGroup("Layout"));
        posY = add(new NumberSetting("y", "Y", "Vertical position (0 = top, 1 = bottom)", y, 0, 1, 0.0001).inGroup("Layout"));
        scale = add(new NumberSetting("scale", "Scale", "Size of the element", 1.0, 0.5, 3.0, 0.05).inGroup("Layout"));
        background = add(new BoolSetting("background", "Background", "Draw a panel behind the element", true).inGroup("Style"));
        shadow = add(new BoolSetting("shadow", "Text shadow", "Shadow under the text", true).inGroup("Style"));
        textColor = add(new ColorSetting("text_color", "Text colour", "Main text colour", 0xFFFFFFFF).inGroup("Style"));
        bgColor = add(new ColorSetting("bg_color", "Background colour", "Panel colour and opacity", 0x900B0D17).inGroup("Style"));
    }

    /** Unscaled content size (without padding). */
    public abstract int[] size(Draw d, GameInfo g);

    /** Draw content with its top-left corner at (0, 0). */
    public abstract void draw(Draw d, GameInfo g);

    /** Whether to draw at all right now (e.g. effects HUD with no effects). */
    public boolean visible(GameInfo g) { return true; }

    /** Full box size in screen pixels (padding + scale). */
    public final int[] box(Draw d, GameInfo g) {
        int[] s = size(d, g);
        int pad = background.on() ? PAD * 2 : 0;
        return new int[]{(int) Math.ceil((s[0] + pad) * scale.get()), (int) Math.ceil((s[1] + pad) * scale.get())};
    }

    public final void renderAt(Draw d, GameInfo g, int sx, int sy) {
        int[] s = size(d, g);
        float sc = scale.f();
        d.push(sx, sy, sc);
        int off = 0;
        if (background.on()) {
            d.roundRect(0, 0, s[0] + PAD * 2, s[1] + PAD * 2, 3, bgColor.argb());
            off = PAD;
        }
        d.push(off, off, 1f);
        draw(d, g);
        d.pop();
        d.pop();
    }

    protected final void text(Draw d, String s, int x, int y) {
        d.text(s, x, y, textColor.argb(), shadow.on());
    }
}
