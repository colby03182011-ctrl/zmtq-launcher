package gg.zmtq.client.fabric.ui;

import gg.zmtq.client.ZmtqCore;
import gg.zmtq.client.fabric.DrawContextDraw;
import gg.zmtq.client.fabric.FabricGameInfo;
import gg.zmtq.client.fabric.ZmtqFabric;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.hud.HudFeature;
import gg.zmtq.client.hud.HudLayout;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;
import org.lwjgl.glfw.GLFW;

/**
 * Drag HUD elements around with live preview.
 *  - drag: move (snaps to edges, centre, grid and other elements; hold Shift to place freely)
 *  - scroll over an element: scale
 *  - right-click: show / hide
 *  - R over an element: reset its position and look
 *  - G: toggle grid
 * Works for any {@link HudFeature}, including ones added later.
 */
public final class HudEditorScreen extends BaseScreen {
    private static final int GRID = 8, SNAP = 5, MARGIN = 3;
    private static boolean grid = false;

    private final ZmtqCore core = ZmtqFabric.CORE;
    private final DrawContextDraw draw = new DrawContextDraw();
    private HudFeature dragging, hovered;
    private int offX, offY;

    public HudEditorScreen(Screen parent) {
        super(Text.literal("Zmtq HUD editor"), parent);
    }

    private List<HudFeature> elements() {
        List<HudFeature> out = new ArrayList<>();
        for (Feature f : core.features.all()) if (f instanceof HudFeature h) out.add(h);
        return out;
    }

    /** x, y, w, h on screen. */
    private int[] box(HudFeature h) {
        FabricGameInfo g = ZmtqFabric.info();
        int[] s = h.box(draw, g);
        return new int[]{HudLayout.toPixel(h.posX.get(), width, s[0]), HudLayout.toPixel(h.posY.get(), height, s[1]), s[0], s[1]};
    }

    private HudFeature at(double mx, double my) {
        List<HudFeature> els = elements();
        for (int i = els.size() - 1; i >= 0; i--) {
            int[] b = box(els.get(i));
            if (mx >= b[0] && mx < b[0] + b[2] && my >= b[1] && my < b[1] + b[3]) return els.get(i);
        }
        return null;
    }

    @Override public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        draw.with(ctx, textRenderer);
        int accent = core.theme.accent.argb();
        if (grid) {
            for (int x = 0; x < width; x += GRID) draw.rect(x, 0, x + 1, height, 0x14FFFFFF);
            for (int y = 0; y < height; y += GRID) draw.rect(0, y, width, y + 1, 0x14FFFFFF);
        }
        draw.rect(width / 2, 0, width / 2 + 1, height, 0x18FFFFFF);
        draw.rect(0, height / 2, width, height / 2 + 1, 0x18FFFFFF);

        hovered = dragging != null ? dragging : at(mouseX, mouseY);
        FabricGameInfo g = ZmtqFabric.info();
        for (HudFeature h : elements()) {
            int[] b = box(h);
            if (g.inWorld() && h.visible(g)) h.renderAt(draw, g, b[0], b[1]);
            else draw.centered(h.name(), b[0] + b[2] / 2, b[1] + b[3] / 2 - 4, 0xFFB0B6D0, true);
            int border = h == hovered ? accent : h.isEnabled() ? 0x60FFFFFF : 0x30FF5C7A;
            draw.rect(b[0] - 1, b[1] - 1, b[0] + b[2] + 1, b[1], border);
            draw.rect(b[0] - 1, b[1] + b[3], b[0] + b[2] + 1, b[1] + b[3] + 1, border);
            draw.rect(b[0] - 1, b[1], b[0], b[1] + b[3], border);
            draw.rect(b[0] + b[2], b[1], b[0] + b[2] + 1, b[1] + b[3], border);
            if (!h.isEnabled()) draw.rect(b[0], b[1], b[0] + b[2], b[1] + b[3], 0x90000000);
        }

        String help = "Drag to move · Scroll to scale · Right-click hide/show · R reset · G grid (" + (grid ? "on" : "off") + ") · Shift = no snap · Esc save";
        int tw = textRenderer.getWidth(help);
        draw.roundRect(width / 2 - tw / 2 - 8, height - 22, width / 2 + tw / 2 + 8, height - 6, 4, 0xD00B0D17);
        draw.centered(help, width / 2, height - 18, 0xFFE8EAF6, false);
        if (hovered != null) {
            String s = hovered.name() + "  " + Math.round(hovered.scale.get() * 100) + "%" + (hovered.isEnabled() ? "" : "  (hidden)");
            draw.roundRect(6, 6, 14 + textRenderer.getWidth(s), 20, 3, 0xD00B0D17);
            draw.text(s, 10, 9, accent, false);
        }
    }

    @Override protected boolean onClick(double mx, double my, int button) {
        HudFeature h = at(mx, my);
        if (h == null) return false;
        if (button == 1) {
            h.toggle();
            return true;
        }
        int[] b = box(h);
        dragging = h;
        offX = (int) mx - b[0];
        offY = (int) my - b[1];
        return true;
    }

    @Override protected void onDrag(double mx, double my, int button) {
        if (dragging == null) return;
        int[] b = box(dragging);
        int x = (int) mx - offX, y = (int) my - offY;
        boolean free = client != null && (GLFW.glfwGetKey(client.getWindow().getHandle(), GLFW.GLFW_KEY_LEFT_SHIFT) == GLFW.GLFW_PRESS);
        if (!free) {
            List<int[]> ox = new ArrayList<>(), oy = new ArrayList<>();
            for (HudFeature o : elements()) {
                if (o == dragging || !o.isEnabled()) continue;
                int[] ob = box(o);
                ox.add(new int[]{ob[0], ob[2]});
                oy.add(new int[]{ob[1], ob[3]});
            }
            x = HudLayout.snapAxis(x, b[2], width, grid ? GRID : 0, SNAP, MARGIN, ox);
            y = HudLayout.snapAxis(y, b[3], height, grid ? GRID : 0, SNAP, MARGIN, oy);
        } else {
            x = HudLayout.clamp(x, 0, width - b[2]);
            y = HudLayout.clamp(y, 0, height - b[3]);
        }
        dragging.posX.set(HudLayout.toFraction(x, width, b[2]));
        dragging.posY.set(HudLayout.toFraction(y, height, b[3]));
    }

    @Override protected void onRelease(double mx, double my, int button) { dragging = null; }

    @Override protected boolean onScroll(double mx, double my, double amount) {
        HudFeature h = at(mx, my);
        if (h == null) return false;
        h.scale.set(h.scale.get() + (amount > 0 ? 0.05 : -0.05));
        return true;
    }

    @Override protected boolean onKey(int key) {
        if (key == GLFW.GLFW_KEY_G) { grid = !grid; return true; }
        if (key == GLFW.GLFW_KEY_R && hovered != null) {
            hovered.posX.reset(); hovered.posY.reset(); hovered.scale.reset();
            return true;
        }
        return false;
    }

    @Override public void removed() { ZmtqFabric.save(); }
}
