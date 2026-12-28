package gg.zmtq.client.fabric.ui;

import gg.zmtq.client.ZmtqCore;
import gg.zmtq.client.config.*;
import gg.zmtq.client.fabric.DrawContextDraw;
import gg.zmtq.client.fabric.PerfApplier;
import gg.zmtq.client.fabric.ZmtqFabric;
import gg.zmtq.client.feature.Category;
import gg.zmtq.client.feature.Feature;
import gg.zmtq.client.hud.Draw;
import java.awt.Color;
import java.util.*;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.text.Text;
import org.lwjgl.glfw.GLFW;

/**
 * The Right-Shift menu: one draggable, scrollable column per category, pill
 * switches, uppercase names, search, and every setting type inline.
 * Left-click toggles a feature, right-click (or the arrow) opens its settings.
 */
public final class ClickGuiScreen extends BaseScreen {
    private static final int COL_W = 118, HEADER = 18, ROW = 15, SROW = 14, PAD = 6;
    private static final Map<Category, int[]> COLUMN_POS = new EnumMap<>(Category.class);
    private static final Map<Category, Integer> SCROLL = new EnumMap<>(Category.class);
    private static final Set<String> EXPANDED = new HashSet<>();
    private static final Set<String> COLOR_OPEN = new HashSet<>();

    private enum Kind { FEATURE, SETTING, COLOR_CHANNEL, RESET }
    private record Row(Kind kind, Category cat, int x, int y, int w, int h, Feature f, Setting<?> s, int channel) {}

    private final ZmtqCore core = ZmtqFabric.CORE;
    private final DrawContextDraw draw = new DrawContextDraw();
    private final long openedAt = System.nanoTime();
    private String search = "";
    private Category draggingCol;
    private int dragOffX, dragOffY;
    private NumberSetting draggingSlider;
    private Row draggingRow;
    private KeySetting listening;
    private TextSetting editing;
    private boolean perfDirty;
    private String tooltip = "";

    public ClickGuiScreen(Screen parent) {
        super(Text.literal("Zmtq"), parent);
    }

    @Override protected void init() {
        int x = 12;
        for (Category c : Category.values()) {
            COLUMN_POS.computeIfAbsent(c, k -> new int[]{0, 40});
            int[] p = COLUMN_POS.get(c);
            if (p[0] == 0) p[0] = x;
            p[0] = Math.min(p[0], Math.max(0, width - COL_W));
            p[1] = Math.min(p[1], Math.max(28, height - 40));
            x += COL_W + 8;
        }
    }

    // ------------------------------------------------------------- layout ---

    private List<Feature> visible(Category c) {
        List<Feature> out = new ArrayList<>();
        Set<Feature> matched = new HashSet<>(core.features.search(search));
        for (Feature f : core.features.inCategory(c)) if (matched.contains(f)) out.add(f);
        return out;
    }

    /** Rows of one column in content coordinates (before scrolling). */
    private List<Row> rows(Category c) {
        int[] p = COLUMN_POS.get(c);
        int x = p[0], y = p[1] + HEADER;
        List<Row> out = new ArrayList<>();
        for (Feature f : visible(c)) {
            out.add(new Row(Kind.FEATURE, c, x, y, COL_W, ROW, f, null, 0));
            y += ROW;
            if (EXPANDED.contains(f.id())) {
                String group = null;
                for (Setting<?> s : f.settings()) {
                    if (!s.group().equals(group == null ? "" : group) && !s.group().isEmpty()) group = s.group();
                    int h = s instanceof NumberSetting ? SROW + 6 : s instanceof MultiSetting m ? SROW * (1 + m.options.size()) : SROW;
                    out.add(new Row(Kind.SETTING, c, x, y, COL_W, h, f, s, 0));
                    y += h;
                    if (s instanceof ColorSetting && COLOR_OPEN.contains(f.id() + "/" + s.id())) {
                        for (int ch = 0; ch < 4; ch++) {
                            out.add(new Row(Kind.COLOR_CHANNEL, c, x, y, COL_W, SROW, f, s, ch));
                            y += SROW;
                        }
                    }
                }
                out.add(new Row(Kind.RESET, c, x, y, COL_W, SROW, f, null, 0));
                y += SROW;
            }
        }
        return out;
    }

    private int maxColumnBottom() { return height - 8; }

    private int scrolled(Category c) { return SCROLL.getOrDefault(c, 0); }

    /** Visible rows with scroll applied. */
    private List<Row> laidOut(Category c) {
        int off = scrolled(c);
        List<Row> out = new ArrayList<>();
        for (Row r : rows(c)) out.add(new Row(r.kind, r.cat, r.x, r.y - off, r.w, r.h, r.f, r.s, r.channel));
        return out;
    }

    private Row rowAt(double mx, double my) {
        for (Category c : Category.values()) {
            int[] p = COLUMN_POS.get(c);
            if (mx < p[0] || mx > p[0] + COL_W || my < p[1] + HEADER || my > maxColumnBottom()) continue;
            for (Row r : laidOut(c)) if (mx >= r.x && mx < r.x + r.w && my >= r.y && my < r.y + r.h) return r;
        }
        return null;
    }

    // ------------------------------------------------------------ drawing ---

    private float anim() {
        if (!core.theme.animations.on()) return 1f;
        double t = (System.nanoTime() - openedAt) / (180e6 / core.theme.animationSpeed.get());
        t = Math.min(1, t);
        return (float) (1 - Math.pow(1 - t, 3));
    }

    private int a(int argb) { return Draw.withAlpha(argb, (float) (anim() * core.theme.opacity.get())); }

    @Override public void render(DrawContext ctx, int mouseX, int mouseY, float delta) {
        draw.with(ctx, textRenderer);
        float t = anim();
        int accent = core.theme.accent.argb();
        tooltip = "";

        ctx.getMatrices().pushMatrix();
        ctx.getMatrices().translate(0, (1 - t) * 8);

        // top bar: brand, search, buttons
        draw.text("ZMTQ", 12, 10, a(accent), true);
        draw.text(" CLIENT " + ZmtqCore.VERSION, 12 + textRenderer.getWidth("ZMTQ"), 10, a(0xFF8B93B5), false);
        int sw = 180, sx = width / 2 - sw / 2;
        draw.roundRect(sx, 5, sx + sw, 21, 4, a(core.theme.panel.argb()));
        boolean typing = editing == null && listening == null;
        String shown = search.isEmpty() ? "Type to search…" : search + (typing && (System.currentTimeMillis() / 500) % 2 == 0 ? "_" : "");
        draw.text(shown, sx + 7, 9, a(search.isEmpty() ? 0xFF5A6285 : 0xFFE8EAF6), false);
        button("HUD EDITOR", width - 12 - 74, 5, 74, mouseX, mouseY);
        button("BENCHMARK", width - 12 - 74 - 6 - 70, 5, 70, mouseX, mouseY);

        for (Category c : Category.values()) drawColumn(c, mouseX, mouseY);

        ctx.getMatrices().popMatrix();

        if (!tooltip.isEmpty()) {
            int tw = textRenderer.getWidth(tooltip);
            draw.roundRect(width / 2 - tw / 2 - 6, height - 20, width / 2 + tw / 2 + 6, height - 6, 3, 0xE00B0D17);
            draw.centered(tooltip, width / 2, height - 16, 0xFFB0B6D0, false);
        }
    }

    private void button(String label, int x, int y, int w, int mx, int my) {
        boolean hover = mx >= x && mx < x + w && my >= y && my < y + 16;
        draw.roundRect(x, y, x + w, y + 16, 4, a(hover ? core.theme.accent.argb() : core.theme.panel.argb()));
        draw.centered(label, x + w / 2, y + 4, a(0xFFFFFFFF), false);
    }

    private void drawColumn(Category c, int mx, int my) {
        int[] p = COLUMN_POS.get(c);
        List<Row> rows = laidOut(c);
        if (rows.isEmpty() && !search.isEmpty()) return;
        int contentBottom = rows.isEmpty() ? p[1] + HEADER : rows.get(rows.size() - 1).y + rows.get(rows.size() - 1).h;
        int bottom = Math.min(contentBottom, maxColumnBottom());
        int panel = core.theme.panel.argb();

        draw.roundRect(p[0], p[1], p[0] + COL_W, bottom + 3, 4, a(panel));
        draw.rect(p[0], p[1] + HEADER - 1, p[0] + COL_W, p[1] + HEADER, a(Draw.withAlpha(core.theme.accent.argb(), 0.7f)));
        draw.text(c.display.toUpperCase(Locale.ROOT), p[0] + PAD, p[1] + 5, a(0xFFFFFFFF), true);
        String count = String.valueOf(visible(c).size());
        draw.text(count, p[0] + COL_W - PAD - textRenderer.getWidth(count), p[1] + 5, a(0xFF5A6285), false);

        draw.ctx().enableScissor(p[0], p[1] + HEADER, p[0] + COL_W, bottom + 3);
        for (Row r : rows) {
            if (r.y + r.h < p[1] + HEADER || r.y > bottom) continue;
            boolean hover = mx >= r.x && mx < r.x + r.w && my >= r.y && my < r.y + r.h && my <= bottom;
            switch (r.kind) {
                case FEATURE -> drawFeature(r, hover);
                case SETTING -> drawSetting(r, hover, mx);
                case COLOR_CHANNEL -> drawChannel(r, hover);
                case RESET -> {
                    draw.text("↺ RESET", r.x + PAD + 4, r.y + 3, a(hover ? 0xFFFF5C7A : 0xFF8B93B5), false);
                    if (hover) tooltip = "Reset all of " + r.f.name() + "'s settings to default";
                }
            }
        }
        draw.ctx().disableScissor();
    }

    private void pill(int x, int y, boolean on, boolean disabled) {
        int accent = core.theme.accent.argb();
        draw.roundRect(x, y, x + 16, y + 8, 4, a(disabled ? 0xFF2A2F45 : on ? accent : 0xFF3A4060));
        int kx = on ? x + 9 : x + 1;
        draw.roundRect(kx, y + 1, kx + 6, y + 7, 3, a(disabled ? 0xFF5A6285 : 0xFFFFFFFF));
    }

    private void drawFeature(Row r, boolean hover) {
        Feature f = r.f;
        List<String> conflicts = core.features.conflicts(f);
        boolean blocked = !conflicts.isEmpty() && !f.isEnabled();
        if (hover) draw.rect(r.x + 2, r.y, r.x + r.w - 2, r.y + r.h, a(0x18FFFFFF));
        if (f.isEnabled() && !f.alwaysOn()) draw.rect(r.x, r.y + 3, r.x + 2, r.y + r.h - 3, a(core.theme.accent.argb()));
        String name = f.name().toUpperCase(Locale.ROOT);
        int col = blocked ? 0xFF5A6285 : f.isEnabled() ? 0xFFFFFFFF : 0xFFB0B6D0;
        draw.text(trim(name, COL_W - 40), r.x + PAD, r.y + 4, a(col), false);
        draw.text(EXPANDED.contains(f.id()) ? "▾" : "▸", r.x + COL_W - 30, r.y + 4, a(0xFF5A6285), false);
        if (!f.alwaysOn()) pill(r.x + COL_W - PAD - 16, r.y + 4, f.isEnabled(), blocked);
        if (hover) tooltip = blocked ? "Off because " + String.join(", ", conflicts) + " is installed (it does the same job)" : f.description();
    }

    private String trim(String s, int max) {
        if (textRenderer.getWidth(s) <= max) return s;
        while (s.length() > 1 && textRenderer.getWidth(s + "…") > max) s = s.substring(0, s.length() - 1);
        return s + "…";
    }

    private void drawSetting(Row r, boolean hover, int mx) {
        Setting<?> s = r.s;
        int x = r.x + PAD + 4, right = r.x + r.w - PAD;
        draw.rect(r.x + 2, r.y, r.x + r.w - 2, r.y + r.h, a(0x22000000));
        int label = s.isDefault() ? 0xFF9AA0C0 : 0xFFE8EAF6;
        String name = trim(s.name(), 64);
        if (hover) tooltip = s.tooltip().isEmpty() ? s.name() : s.tooltip();

        if (s instanceof BoolSetting b) {
            draw.text(name, x, r.y + 3, a(label), false);
            pill(right - 16, r.y + 3, b.on(), false);
        } else if (s instanceof NumberSetting n) {
            String v = n.step >= 1 ? String.valueOf(n.i()) : String.format(n.step >= 0.1 ? "%.1f" : "%.2f", n.get());
            draw.text(name, x, r.y + 2, a(label), false);
            draw.text(v, right - textRenderer.getWidth(v), r.y + 2, a(0xFFFFFFFF), false);
            int by = r.y + r.h - 6;
            draw.rect(x, by, right, by + 2, a(0xFF3A4060));
            int fx = x + (int) ((right - x) * n.fraction());
            draw.rect(x, by, fx, by + 2, a(core.theme.accent.argb()));
            draw.rect(fx - 1, by - 2, fx + 2, by + 4, a(0xFFFFFFFF));
        } else if (s instanceof EnumSetting e) {
            draw.text(name, x, r.y + 3, a(label), false);
            String v = "‹ " + e.get() + " ›";
            draw.text(trim(v, 70), right - Math.min(70, textRenderer.getWidth(v)), r.y + 3, a(core.theme.accent.argb()), false);
        } else if (s instanceof ColorSetting c) {
            draw.text(name, x, r.y + 3, a(label), false);
            draw.rect(right - 18, r.y + 2, right, r.y + r.h - 2, 0xFF000000);
            draw.rect(right - 17, r.y + 3, right - 1, r.y + r.h - 3, c.argb());
        } else if (s instanceof KeySetting k) {
            draw.text(name, x, r.y + 3, a(label), false);
            String v = listening == k ? "press a key…" : KeySetting.describe(k.key());
            draw.text(v, right - textRenderer.getWidth(v), r.y + 3, a(listening == k ? core.theme.accent.argb() : 0xFFFFFFFF), false);
        } else if (s instanceof TextSetting t) {
            String v = t.get() + (editing == t && (System.currentTimeMillis() / 500) % 2 == 0 ? "_" : "");
            draw.text(name, x, r.y + 3, a(label), false);
            draw.text(trim(v, 56), right - Math.min(56, textRenderer.getWidth(v)), r.y + 3, a(editing == t ? core.theme.accent.argb() : 0xFFFFFFFF), false);
        } else if (s instanceof MultiSetting m) {
            draw.text(name, x, r.y + 3, a(label), false);
            for (int i = 0; i < m.options.size(); i++) {
                int oy = r.y + SROW * (i + 1);
                String o = m.options.get(i);
                draw.text(o, x + 6, oy + 3, a(m.has(o) ? 0xFFFFFFFF : 0xFF8B93B5), false);
                pill(right - 16, oy + 3, m.has(o), false);
            }
        }
    }

    private static float[] hsv(int argb) { return Color.RGBtoHSB((argb >> 16) & 255, (argb >> 8) & 255, argb & 255, null); }

    private void drawChannel(Row r, boolean hover) {
        ColorSetting c = (ColorSetting) r.s;
        float[] h = hsv(c.argb());
        String[] names = {"Hue", "Sat", "Val", "Alpha"};
        float v = switch (r.channel) { case 0 -> h[0]; case 1 -> h[1]; case 2 -> h[2]; default -> c.alpha() / 255f; };
        int x = r.x + PAD + 34, right = r.x + r.w - PAD, y = r.y + 5;
        draw.text(names[r.channel], r.x + PAD + 8, r.y + 3, a(0xFF8B93B5), false);
        int steps = 24;
        for (int i = 0; i < steps; i++) {
            float t = i / (float) (steps - 1);
            int col = switch (r.channel) {
                case 0 -> Color.HSBtoRGB(t, 1, 1);
                case 1 -> Color.HSBtoRGB(h[0], t, h[2]);
                case 2 -> Color.HSBtoRGB(h[0], h[1], t);
                default -> Draw.withAlpha(c.argb() | 0xFF000000, t);
            } | (r.channel == 3 ? 0 : 0xFF000000);
            int x1 = x + (right - x) * i / steps, x2 = x + (right - x) * (i + 1) / steps;
            draw.rect(x1, y, x2, y + 4, col);
        }
        int kx = x + (int) ((right - x) * v);
        draw.rect(kx - 1, y - 2, kx + 1, y + 6, 0xFFFFFFFF);
        if (hover) tooltip = "Drag to change " + names[r.channel].toLowerCase(Locale.ROOT);
    }

    // -------------------------------------------------------------- input ---

    @Override protected boolean onClick(double mx, double my, int button) {
        listening = null;
        if (editing != null) editing = null;

        if (my >= 5 && my < 21) {
            if (mx >= width - 12 - 74 && mx < width - 12) {
                client.setScreen(new HudEditorScreen(this));
                return true;
            }
            if (mx >= width - 12 - 74 - 6 - 70 && mx < width - 12 - 80) {
                close();
                ZmtqFabric.toggleBenchmark(client);
                return true;
            }
        }
        // column headers: drag
        for (Category c : Category.values()) {
            int[] p = COLUMN_POS.get(c);
            if (mx >= p[0] && mx < p[0] + COL_W && my >= p[1] && my < p[1] + HEADER) {
                draggingCol = c;
                dragOffX = (int) mx - p[0];
                dragOffY = (int) my - p[1];
                return true;
            }
        }
        Row r = rowAt(mx, my);
        if (r == null) return false;
        switch (r.kind) {
            case FEATURE -> {
                boolean arrow = mx >= r.x + COL_W - 34 && mx < r.x + COL_W - 22;
                if (button == 1 || arrow || r.f.alwaysOn()) {
                    if (!EXPANDED.remove(r.f.id())) EXPANDED.add(r.f.id());
                } else if (button == 0) {
                    if (r.f.isEnabled() || core.features.canEnable(r.f)) r.f.toggle();
                }
            }
            case RESET -> {
                r.f.resetToDefaults();
                markPerf(r.f);
            }
            case SETTING -> clickSetting(r, mx, my, button);
            case COLOR_CHANNEL -> { draggingRow = r; dragChannel(r, mx); }
        }
        return true;
    }

    private void markPerf(Feature f) { if (f == core.performance) perfDirty = true; }

    private void clickSetting(Row r, double mx, double my, int button) {
        Setting<?> s = r.s;
        markPerf(r.f);
        if (button == 2) { s.reset(); return; } // middle click = reset this one
        if (s instanceof BoolSetting b) b.toggle();
        else if (s instanceof NumberSetting n) { draggingSlider = n; draggingRow = r; dragSlider(r, mx); }
        else if (s instanceof EnumSetting e) {
            e.cycle(button == 1 ? -1 : 1);
            if (r.f == core.performance && s == core.performance.preset) core.performance.applyPreset(e.get());
        } else if (s instanceof ColorSetting) {
            String key = r.f.id() + "/" + s.id();
            if (!COLOR_OPEN.remove(key)) COLOR_OPEN.add(key);
        } else if (s instanceof KeySetting k) listening = k;
        else if (s instanceof TextSetting t) editing = t;
        else if (s instanceof MultiSetting m) {
            int i = (int) ((my - r.y) / SROW) - 1;
            if (i >= 0 && i < m.options.size()) m.toggle(m.options.get(i));
        }
    }

    private void dragSlider(Row r, double mx) {
        int x = r.x + PAD + 4, right = r.x + r.w - PAD;
        draggingSlider.setFraction((mx - x) / (right - x));
        if (r.f == core.performance) core.performance.preset.set("Custom");
    }

    private void dragChannel(Row r, double mx) {
        ColorSetting c = (ColorSetting) r.s;
        int x = r.x + PAD + 34, right = r.x + r.w - PAD;
        float v = (float) Math.max(0, Math.min(1, (mx - x) / (right - x)));
        float[] h = hsv(c.argb());
        if (r.channel == 3) { c.setAlpha(Math.round(v * 255)); return; }
        h[r.channel] = v;
        int rgb = Color.HSBtoRGB(h[0], h[1], h[2]) & 0xFFFFFF;
        c.set((c.alpha() << 24) | rgb);
    }

    @Override protected void onDrag(double mx, double my, int button) {
        if (draggingCol != null) {
            int[] p = COLUMN_POS.get(draggingCol);
            p[0] = Math.max(0, Math.min(width - COL_W, (int) mx - dragOffX));
            p[1] = Math.max(26, Math.min(height - HEADER, (int) my - dragOffY));
        } else if (draggingSlider != null && draggingRow != null) {
            dragSlider(draggingRow, mx);
        } else if (draggingRow != null && draggingRow.kind == Kind.COLOR_CHANNEL) {
            dragChannel(draggingRow, mx);
        }
    }

    @Override protected void onRelease(double mx, double my, int button) {
        draggingCol = null;
        draggingSlider = null;
        draggingRow = null;
    }

    @Override protected boolean onScroll(double mx, double my, double amount) {
        for (Category c : Category.values()) {
            int[] p = COLUMN_POS.get(c);
            if (mx < p[0] || mx >= p[0] + COL_W || my < p[1]) continue;
            List<Row> rows = rows(c);
            if (rows.isEmpty()) return true;
            Row last = rows.get(rows.size() - 1);
            int overflow = Math.max(0, last.y + last.h - maxColumnBottom());
            SCROLL.put(c, Math.max(0, Math.min(overflow, scrolled(c) - (int) (amount * 18))));
            return true;
        }
        return false;
    }

    @Override protected boolean onKey(int key) {
        if (listening != null) {
            listening.set(key == GLFW.GLFW_KEY_ESCAPE || key == GLFW.GLFW_KEY_BACKSPACE ? KeySetting.NONE : key);
            listening = null;
            return true;
        }
        if (editing != null) {
            if (key == GLFW.GLFW_KEY_BACKSPACE && !editing.get().isEmpty()) editing.set(editing.get().substring(0, editing.get().length() - 1));
            if (key == GLFW.GLFW_KEY_ENTER || key == GLFW.GLFW_KEY_ESCAPE) editing = null;
            return true;
        }
        if (key == GLFW.GLFW_KEY_BACKSPACE && !search.isEmpty()) {
            search = search.substring(0, search.length() - 1);
            return true;
        }
        if (key == core.theme.menuKey.key() && search.isEmpty()) {
            close();
            return true;
        }
        return false;
    }

    @Override protected boolean onChar(String s) {
        if (editing != null) { editing.set(editing.get() + s); return true; }
        if (listening != null) return true;
        if (search.length() < 32 && !s.isBlank() || (!search.isEmpty() && s.equals(" "))) {
            search += s;
            for (Category c : Category.values()) SCROLL.put(c, 0);
            return true;
        }
        return false;
    }

    @Override public void removed() {
        if (perfDirty && client != null) PerfApplier.apply(client);
        perfDirty = false;
        ZmtqFabric.save();
    }
}
