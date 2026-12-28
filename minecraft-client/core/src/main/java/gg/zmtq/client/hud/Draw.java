package gg.zmtq.client.hud;

/**
 * Minimal drawing surface. The Fabric layer implements it over DrawContext;
 * tests implement it with a recorder. Keeping HUD code behind this interface
 * means HUD elements don't depend on Minecraft classes and can be reused on
 * other versions (e.g. a 1.8.9 Forge port).
 */
public interface Draw {
    void rect(int x1, int y1, int x2, int y2, int argb);
    void text(String s, int x, int y, int argb, boolean shadow);
    int textWidth(String s);
    int fontHeight();
    /** Draw a game item stack (opaque handle from {@link GameInfo}); no-op if unsupported. */
    default void item(Object stack, int x, int y) {}
    void push(float x, float y, float scale);
    void pop();

    /** Rounded rectangle built from plain fills (cheap: a few quads). */
    default void roundRect(int x1, int y1, int x2, int y2, int r, int argb) {
        r = Math.max(0, Math.min(r, Math.min((x2 - x1) / 2, (y2 - y1) / 2)));
        if (r == 0) { rect(x1, y1, x2, y2, argb); return; }
        rect(x1 + r, y1, x2 - r, y2, argb);
        rect(x1, y1 + r, x1 + r, y2 - r, argb);
        rect(x2 - r, y1 + r, x2, y2 - r, argb);
        for (int i = 0; i < r; i++) {
            double dy = r - i - 0.5;
            int dx = (int) Math.round(r - Math.sqrt(r * r - dy * dy));
            rect(x1 + dx, y1 + i, x1 + r, y1 + i + 1, argb);
            rect(x2 - r, y1 + i, x2 - dx, y1 + i + 1, argb);
            rect(x1 + dx, y2 - i - 1, x1 + r, y2 - i, argb);
            rect(x2 - r, y2 - i - 1, x2 - dx, y2 - i, argb);
        }
    }

    default void centered(String s, int cx, int y, int argb, boolean shadow) {
        text(s, cx - textWidth(s) / 2, y, argb, shadow);
    }

    static int withAlpha(int argb, float alpha) {
        int a = Math.round(((argb >>> 24) & 0xFF) * Math.max(0, Math.min(1, alpha)));
        return (a << 24) | (argb & 0xFFFFFF);
    }

    static int lerpColor(int a, int b, float t) {
        t = Math.max(0, Math.min(1, t));
        int r = 0;
        for (int sh = 0; sh <= 24; sh += 8) {
            int ca = (a >>> sh) & 0xFF, cb = (b >>> sh) & 0xFF;
            r |= (Math.round(ca + (cb - ca) * t) & 0xFF) << sh;
        }
        return r;
    }
}
