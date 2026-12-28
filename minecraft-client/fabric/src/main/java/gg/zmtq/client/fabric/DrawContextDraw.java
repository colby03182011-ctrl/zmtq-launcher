package gg.zmtq.client.fabric;

import gg.zmtq.client.hud.Draw;
import net.minecraft.client.font.TextRenderer;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.item.ItemStack;

/** {@link Draw} over Minecraft's DrawContext (1.21.6+ 2D matrix stack). */
public final class DrawContextDraw implements Draw {
    private DrawContext ctx;
    private TextRenderer font;

    public DrawContextDraw with(DrawContext ctx, TextRenderer font) {
        this.ctx = ctx;
        this.font = font;
        return this;
    }

    public DrawContext ctx() { return ctx; }

    @Override public void rect(int x1, int y1, int x2, int y2, int argb) {
        if (x2 > x1 && y2 > y1 && (argb >>> 24) != 0) ctx.fill(x1, y1, x2, y2, argb);
    }
    @Override public void text(String s, int x, int y, int argb, boolean shadow) {
        if (!s.isEmpty()) ctx.drawText(font, s, x, y, argb, shadow);
    }
    @Override public int textWidth(String s) { return font.getWidth(s); }
    @Override public int fontHeight() { return font.fontHeight; }
    @Override public void item(Object stack, int x, int y) {
        if (stack instanceof ItemStack s && !s.isEmpty()) ctx.drawItem(s, x, y);
    }
    @Override public void push(float x, float y, float scale) {
        ctx.getMatrices().pushMatrix();
        ctx.getMatrices().translate(x, y);
        if (scale != 1f) ctx.getMatrices().scale(scale, scale);
    }
    @Override public void pop() { ctx.getMatrices().popMatrix(); }
}
