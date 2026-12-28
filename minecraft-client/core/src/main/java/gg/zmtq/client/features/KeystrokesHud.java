package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.ColorSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.GameInfo.Key;
import gg.zmtq.client.hud.HudFeature;

/** WASD + mouse buttons (+ space) with press highlighting and CPS. */
public class KeystrokesHud extends HudFeature {
    private static final int K = 22, G = 2;
    public final BoolSetting showMouse, showSpace, showCps;
    public final ColorSetting pressed, idle;

    public KeystrokesHud() {
        super("keystrokes", "Keystrokes", "Shows movement keys and clicks", true, 0.005, 0.80);
        showMouse = add(new BoolSetting("mouse", "Mouse buttons", "Show LMB / RMB", true));
        showSpace = add(new BoolSetting("space", "Space bar", "Show the jump key", true));
        showCps = add(new BoolSetting("cps", "CPS on buttons", "Show clicks per second on the mouse keys", true));
        pressed = add(new ColorSetting("pressed", "Pressed colour", "Key colour while held", 0xD09B5CFF).inGroup("Style"));
        idle = add(new ColorSetting("idle", "Idle colour", "Key colour when not held", 0x900B0D17).inGroup("Style"));
        background.set(false);
    }

    @Override public int[] size(Draw d, GameInfo g) {
        int h = K * 2 + G;
        if (showMouse.on()) h += K + G;
        if (showSpace.on()) h += 10 + G;
        return new int[]{K * 3 + G * 2, h};
    }

    private void key(Draw d, int x, int y, int w, int h, String label, boolean down) {
        d.roundRect(x, y, x + w, y + h, 3, down ? pressed.argb() : idle.argb());
        if (!label.isEmpty()) d.centered(label, x + w / 2, y + (h - d.fontHeight()) / 2 + 1, down ? 0xFFFFFFFF : textColor.argb(), shadow.on());
    }

    @Override public void draw(Draw d, GameInfo g) {
        key(d, K + G, 0, K, K, "W", g.key(Key.FORWARD));
        key(d, 0, K + G, K, K, "A", g.key(Key.LEFT));
        key(d, K + G, K + G, K, K, "S", g.key(Key.BACK));
        key(d, (K + G) * 2, K + G, K, K, "D", g.key(Key.RIGHT));
        int y = (K + G) * 2;
        if (showMouse.on()) {
            int w = (K * 3 + G) / 2;
            key(d, 0, y, w, K, showCps.on() ? "LMB " + g.cps(0) : "LMB", g.key(Key.ATTACK));
            key(d, w + G, y, w, K, showCps.on() ? "RMB " + g.cps(1) : "RMB", g.key(Key.USE));
            y += K + G;
        }
        if (showSpace.on()) {
            d.roundRect(0, y, K * 3 + G * 2, y + 10, 3, g.key(Key.JUMP) ? pressed.argb() : idle.argb());
            d.rect(K, y + 4, K * 2 + G * 2, y + 6, 0xC0FFFFFF);
        }
    }
}
