package gg.zmtq.client.hud;

import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.feature.FeatureRegistry;

/** Draws every enabled HUD element. Called once per frame by the loader layer. */
public final class HudRenderer {
    private final FeatureRegistry registry;

    public HudRenderer(FeatureRegistry registry) { this.registry = registry; }

    public void render(Draw d, GameInfo g, int screenW, int screenH) {
        if (!g.inWorld()) return;
        for (Feature f : registry.all()) {
            if (!(f instanceof HudFeature h) || !h.isEnabled() || !h.visible(g)) continue;
            int[] b = h.box(d, g);
            int x = HudLayout.toPixel(h.posX.get(), screenW, b[0]);
            int y = HudLayout.toPixel(h.posY.get(), screenH, b[1]);
            h.renderAt(d, g, x, y);
        }
    }
}
