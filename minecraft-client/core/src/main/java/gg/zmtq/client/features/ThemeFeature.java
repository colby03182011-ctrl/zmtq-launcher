package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.config.KeySetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;

/** Menu look and the key that opens it. Always on. */
public class ThemeFeature extends Feature {
    public final KeySetting menuKey;
    public final ColorSetting accent, panel;
    public final NumberSetting opacity, animationSpeed;
    public final BoolSetting animations, dimBackground;

    public ThemeFeature() {
        super("client", "Client menu", "Menu key, colours and animations", Category.CLIENT, true);
        menuKey = add(new KeySetting("menu_key", "Menu key", "Opens this menu", 344 /* Right Shift */));
        accent = add(new ColorSetting("accent", "Accent colour", "Highlight colour", 0xFF9B5CFF));
        panel = add(new ColorSetting("panel", "Panel colour", "Window background", 0xE00E1222));
        opacity = add(new NumberSetting("opacity", "Opacity", "Menu opacity", 0.92, 0.4, 1, 0.02));
        animations = add(new BoolSetting("animations", "Animations", "Smooth open/close and hover effects", true));
        animationSpeed = add(new NumberSetting("animation_speed", "Animation speed", "Higher = snappier", 1.0, 0.3, 3, 0.1));
        dimBackground = add(new BoolSetting("dim", "Dim game", "Darken the game behind the menu", true));
    }

    @Override public boolean alwaysOn() { return true; }
}
