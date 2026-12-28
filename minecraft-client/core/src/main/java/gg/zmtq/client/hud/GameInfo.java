package gg.zmtq.client.hud;

import java.util.List;

/** Read-only game state for HUD elements, provided by the loader layer. */
public interface GameInfo {
    enum Key { FORWARD, BACK, LEFT, RIGHT, JUMP, SNEAK, ATTACK, USE }

    record ArmorPiece(String slot, String name, int damage, int maxDamage, Object stack) {
        public float fraction() { return maxDamage <= 0 ? 1f : 1f - (float) damage / maxDamage; }
    }

    record Effect(String name, int amplifier, int durationTicks, boolean infinite) {
        public String time() {
            if (infinite) return "**:**";
            int s = durationTicks / 20;
            return String.format("%d:%02d", s / 60, s % 60);
        }
        public String roman() {
            String[] r = {"", " II", " III", " IV", " V", " VI", " VII", " VIII", " IX", " X"};
            return amplifier < r.length ? r[amplifier] : " " + (amplifier + 1);
        }
    }

    boolean inWorld();
    int fps();
    int ping();
    double x();
    double y();
    double z();
    float yaw();
    String facing();
    boolean key(Key k);
    boolean sprinting();
    boolean sneaking();
    List<ArmorPiece> armor();
    Object mainHand();
    List<Effect> effects();
    String serverAddress();
    int cps(int button);
}
