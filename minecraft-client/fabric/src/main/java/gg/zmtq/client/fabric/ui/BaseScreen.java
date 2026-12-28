package gg.zmtq.client.fabric.ui;

import gg.zmtq.client.fabric.ZmtqFabric;
import net.minecraft.client.gui.Click;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.input.CharInput;
import net.minecraft.client.input.KeyInput;
import net.minecraft.text.Text;

/**
 * All version-specific input plumbing lives here (1.21.9+ Click / KeyInput /
 * CharInput API). Screens below only see plain x / y / button / key values,
 * so porting to another Minecraft version means touching only this file.
 */
public abstract class BaseScreen extends Screen {
    protected final Screen parent;

    protected BaseScreen(Text title, Screen parent) {
        super(title);
        this.parent = parent;
    }

    protected abstract boolean onClick(double x, double y, int button);
    protected void onRelease(double x, double y, int button) {}
    protected void onDrag(double x, double y, int button) {}
    protected boolean onScroll(double x, double y, double amount) { return false; }
    /** Return true to consume (e.g. while binding a key, so Esc doesn't close the screen). */
    protected boolean onKey(int key) { return false; }
    protected boolean onChar(String s) { return false; }

    @Override public boolean mouseClicked(Click click, boolean doubled) {
        return onClick(click.x(), click.y(), click.button()) || super.mouseClicked(click, doubled);
    }
    @Override public boolean mouseReleased(Click click) {
        onRelease(click.x(), click.y(), click.button());
        return super.mouseReleased(click);
    }
    @Override public boolean mouseDragged(Click click, double dx, double dy) {
        onDrag(click.x(), click.y(), click.button());
        return true;
    }
    @Override public boolean mouseScrolled(double x, double y, double horizontal, double vertical) {
        return onScroll(x, y, vertical) || super.mouseScrolled(x, y, horizontal, vertical);
    }
    @Override public boolean keyPressed(KeyInput input) {
        return onKey(input.key()) || super.keyPressed(input);
    }
    @Override public boolean charTyped(CharInput input) {
        return onChar(new String(Character.toChars(input.codepoint()))) || super.charTyped(input);
    }

    @Override public boolean shouldPause() { return false; }

    /** A flat dim instead of vanilla's blur: cheaper, and the game stays visible. */
    @Override public void renderBackground(DrawContext ctx, int mouseX, int mouseY, float delta) {
        if (ZmtqFabric.CORE.theme.dimBackground.on()) ctx.fill(0, 0, width, height, 0x70000000);
    }

    @Override public void close() {
        ZmtqFabric.save();
        if (client != null) client.setScreen(parent);
    }
}
