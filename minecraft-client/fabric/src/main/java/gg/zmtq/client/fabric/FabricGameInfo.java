package gg.zmtq.client.fabric;

import gg.zmtq.client.ZmtqCore;
import gg.zmtq.client.hud.GameInfo;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.network.PlayerListEntry;
import net.minecraft.entity.EquipmentSlot;
import net.minecraft.entity.effect.StatusEffectInstance;
import net.minecraft.item.ItemStack;

/** Reads HUD data from the running game. Every method tolerates "no world". */
public final class FabricGameInfo implements GameInfo {
    private static final EquipmentSlot[] ARMOR = {EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET};
    private final MinecraftClient mc;
    private final ZmtqCore core;

    public FabricGameInfo(MinecraftClient mc, ZmtqCore core) {
        this.mc = mc;
        this.core = core;
    }

    @Override public boolean inWorld() { return mc.player != null && mc.world != null; }
    @Override public int fps() { return mc.getCurrentFps(); }

    @Override public int ping() {
        if (mc.player == null || mc.getNetworkHandler() == null) return -1;
        PlayerListEntry e = mc.getNetworkHandler().getPlayerListEntry(mc.player.getUuid());
        return e == null ? -1 : e.getLatency();
    }

    @Override public double x() { return mc.player == null ? 0 : mc.player.getX(); }
    @Override public double y() { return mc.player == null ? 0 : mc.player.getY(); }
    @Override public double z() { return mc.player == null ? 0 : mc.player.getZ(); }
    @Override public float yaw() { return mc.player == null ? 0 : mc.player.getYaw(); }

    @Override public String facing() {
        if (mc.player == null) return "";
        String s = mc.player.getHorizontalFacing().asString();
        return s.substring(0, 1).toUpperCase(Locale.ROOT) + s.substring(1);
    }

    @Override public boolean key(Key k) {
        var o = mc.options;
        return switch (k) {
            case FORWARD -> o.forwardKey.isPressed();
            case BACK -> o.backKey.isPressed();
            case LEFT -> o.leftKey.isPressed();
            case RIGHT -> o.rightKey.isPressed();
            case JUMP -> o.jumpKey.isPressed();
            case SNEAK -> o.sneakKey.isPressed();
            case ATTACK -> o.attackKey.isPressed();
            case USE -> o.useKey.isPressed();
        };
    }

    @Override public boolean sprinting() { return mc.player != null && mc.player.isSprinting(); }
    @Override public boolean sneaking() { return mc.player != null && mc.player.isSneaking(); }

    private static ArmorPiece piece(String slot, ItemStack s) {
        return new ArmorPiece(slot, s.getName().getString(), s.getDamage(), s.isDamageable() ? s.getMaxDamage() : 0, s);
    }

    @Override public List<ArmorPiece> armor() {
        List<ArmorPiece> out = new ArrayList<>(4);
        if (mc.player == null) return out;
        for (EquipmentSlot slot : ARMOR) {
            ItemStack s = mc.player.getEquippedStack(slot);
            if (!s.isEmpty()) out.add(piece(slot.getName(), s));
        }
        return out;
    }

    @Override public Object mainHand() {
        if (mc.player == null) return null;
        ItemStack s = mc.player.getMainHandStack();
        return s.isEmpty() ? null : piece("mainhand", s);
    }

    @Override public List<Effect> effects() {
        List<Effect> out = new ArrayList<>();
        if (mc.player == null) return out;
        for (StatusEffectInstance e : mc.player.getStatusEffects()) {
            out.add(new Effect(e.getEffectType().value().getName().getString(), e.getAmplifier(), e.getDuration(), e.isInfinite()));
        }
        return out;
    }

    @Override public String serverAddress() {
        var entry = mc.getCurrentServerEntry();
        return entry == null ? "" : entry.address;
    }

    @Override public int cps(int button) {
        long now = System.nanoTime();
        return (button == 0 ? core.leftClicks : core.rightClicks).cps(now);
    }
}
