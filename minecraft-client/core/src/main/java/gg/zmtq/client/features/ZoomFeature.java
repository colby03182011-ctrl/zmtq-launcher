package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.KeySetting;
import gg.zmtq.client.config.NumberSetting;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;
import java.util.Set;

/** Hold a key to zoom; scroll while zoomed to change the amount. */
public class ZoomFeature extends Feature {
    public final KeySetting key;
    public final NumberSetting factor;
    public final BoolSetting scroll, smooth, cinematic;
    private boolean held;
    private double current = 1, extra = 1;

    public ZoomFeature() {
        super("zoom", "Zoom", "Hold a key to zoom in like a spyglass", Category.VISUAL, true);
        key = add(new KeySetting("zoom_key", "Zoom key", "Hold to zoom", 67 /* C */));
        factor = add(new NumberSetting("factor", "Zoom", "How far to zoom", 4, 1.5, 12, 0.5));
        scroll = add(new BoolSetting("scroll", "Scroll to adjust", "Mouse wheel changes zoom while held", true));
        smooth = add(new BoolSetting("smooth", "Smooth", "Animate in and out", true));
        cinematic = add(new BoolSetting("cinematic", "Smooth camera", "Use cinematic camera while zoomed", false));
    }

    /** Zoom mods that would fight over the FOV. */
    @Override public Set<String> incompatibleMods() { return Set.of("ok_zoomer", "logical_zoom", "zoomify"); }

    public void setHeld(boolean h) {
        if (!h) extra = 1;
        held = h && isEnabled();
    }
    public boolean held() { return held; }

    /** Returns true if the scroll was used for zoom (so the hotbar shouldn't scroll). */
    public boolean onScroll(double amount) {
        if (!held || !scroll.on()) return false;
        extra = Math.max(0.25, Math.min(4, extra * (amount > 0 ? 1.15 : 1 / 1.15)));
        return true;
    }

    /** Call once per frame with seconds since the last frame; returns the FOV multiplier. */
    public double update(double dt) {
        double target = held ? 1.0 / (factor.get() * extra) : 1.0;
        if (!smooth.on()) current = target;
        else current += (target - current) * Math.min(1, dt * 14);
        if (Math.abs(current - target) < 1e-4) current = target;
        return current;
    }

    public double multiplier() { return current; }
}
