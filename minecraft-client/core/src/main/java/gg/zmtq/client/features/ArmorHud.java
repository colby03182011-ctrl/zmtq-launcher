package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.config.EnumSetting;
import gg.zmtq.client.hud.Draw;
import gg.zmtq.client.hud.GameInfo;
import gg.zmtq.client.hud.HudFeature;
import java.util.ArrayList;
import java.util.List;

/** Armor and held item with durability. */
public class ArmorHud extends HudFeature {
    public final EnumSetting mode;
    public final BoolSetting mainHand;

    public ArmorHud() {
        super("armor", "Armor status", "Armor pieces and durability", true, 0.995, 0.5);
        mode = add(new EnumSetting("mode", "Durability", "How durability is shown", "Value", List.of("Value", "Percent", "Bar")));
        mainHand = add(new BoolSetting("main_hand", "Held item", "Also show the item in your hand", true));
        background.set(false);
    }

    private List<GameInfo.ArmorPiece> pieces(GameInfo g) {
        List<GameInfo.ArmorPiece> l = new ArrayList<>(g.armor());
        if (mainHand.on() && g.mainHand() instanceof GameInfo.ArmorPiece p) l.add(p);
        return l;
    }

    @Override public boolean visible(GameInfo g) { return !pieces(g).isEmpty(); }

    private String label(GameInfo.ArmorPiece p) {
        if (p.maxDamage() <= 0) return "";
        return switch (mode.get()) {
            case "Percent" -> Math.round(p.fraction() * 100) + "%";
            case "Bar" -> "";
            default -> String.valueOf(p.maxDamage() - p.damage());
        };
    }

    @Override public int[] size(Draw d, GameInfo g) {
        int w = 16;
        for (GameInfo.ArmorPiece p : pieces(g)) w = Math.max(w, 18 + (mode.is("Bar") ? 30 : d.textWidth(label(p))));
        return new int[]{w, Math.max(16, pieces(g).size() * 17 - 1)};
    }

    @Override public void draw(Draw d, GameInfo g) {
        int y = 0;
        for (GameInfo.ArmorPiece p : pieces(g)) {
            d.item(p.stack(), 0, y);
            int col = Draw.lerpColor(0xFFFF5C7A, 0xFF3DDC97, p.fraction());
            if (mode.is("Bar") && p.maxDamage() > 0) {
                d.rect(18, y + 7, 48, y + 10, 0x80000000);
                d.rect(18, y + 7, 18 + Math.round(30 * p.fraction()), y + 10, col);
            } else {
                d.text(label(p), 18, y + 4, col, shadow.on());
            }
            y += 17;
        }
    }
}
