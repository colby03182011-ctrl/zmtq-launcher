package gg.zmtq.client.hud;

import com.google.gson.JsonObject;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.feature.FeatureRegistry;
import java.util.List;

/**
 * Pure layout math for the HUD: fractions <-> pixels and snapping.
 *
 * Positions are stored as a fraction of the free space (screen size minus
 * element size), so an element in a corner stays in that corner at any
 * resolution or GUI scale.
 */
public final class HudLayout {
    private HudLayout() {}

    public static int toPixel(double fraction, int screen, int size) {
        return (int) Math.round(fraction * Math.max(0, screen - size));
    }

    public static double toFraction(int pixel, int screen, int size) {
        int free = screen - size;
        if (free <= 0) return 0;
        return Math.max(0, Math.min(1, (double) pixel / free));
    }

    /** A box already on screen: x, y, w, h. */
    public record Box(int x, int y, int w, int h) {}

    /**
     * Snap one axis. Candidates: screen edges (with margin), screen centre,
     * grid lines, and the edges/centres of other elements. Returns the snapped
     * position, or {@code pos} when nothing is within {@code threshold}.
     */
    public static int snapAxis(int pos, int size, int screen, int grid, int threshold, int margin, List<int[]> others) {
        int best = pos;
        int bestDist = threshold + 1;
        int[][] cands = new int[3][];
        cands[0] = new int[]{margin, screen - size - margin, (screen - size) / 2};
        cands[1] = new int[0];
        if (grid > 1) {
            int g0 = Math.round((float) pos / grid) * grid;
            cands[1] = new int[]{g0, Math.round((float) (pos + size) / grid) * grid - size};
        }
        cands[2] = new int[others.size() * 5];
        int i = 0;
        for (int[] o : others) { // o = {start, size}
            int s = o[0], e = o[0] + o[1];
            cands[2][i++] = s;              // align starts
            cands[2][i++] = e - size;       // align ends
            cands[2][i++] = e;              // sit after
            cands[2][i++] = s - size;       // sit before
            cands[2][i++] = s + o[1] / 2 - size / 2; // centres
        }
        for (int[] group : cands) for (int c : group) {
            int d = Math.abs(c - pos);
            if (d < bestDist) { bestDist = d; best = c; }
        }
        return clamp(best, 0, Math.max(0, screen - size));
    }

    public static int clamp(int v, int lo, int hi) { return Math.max(lo, Math.min(hi, v)); }

    /** Export only layout (position, scale, visibility) of every HUD element. */
    public static JsonObject export(FeatureRegistry reg) {
        JsonObject root = new JsonObject();
        root.addProperty("type", "zmtq-hud-layout");
        root.addProperty("version", 1);
        JsonObject els = new JsonObject();
        for (Feature f : reg.all()) {
            if (!(f instanceof HudFeature h)) continue;
            JsonObject o = new JsonObject();
            o.addProperty("x", h.posX.get());
            o.addProperty("y", h.posY.get());
            o.addProperty("scale", h.scale.get());
            o.addProperty("visible", h.isEnabled());
            els.add(h.id(), o);
        }
        root.add("elements", els);
        return root;
    }

    public static void apply(FeatureRegistry reg, JsonObject root) {
        if (!root.has("elements")) throw new IllegalArgumentException("not a HUD layout");
        JsonObject els = root.getAsJsonObject("elements");
        for (Feature f : reg.all()) {
            if (!(f instanceof HudFeature h) || !els.has(h.id())) continue;
            JsonObject o = els.getAsJsonObject(h.id());
            h.posX.fromJson(o.get("x"));
            h.posY.fromJson(o.get("y"));
            h.scale.fromJson(o.get("scale"));
            if (o.has("visible")) h.setEnabled(o.get("visible").getAsBoolean());
        }
    }
}
