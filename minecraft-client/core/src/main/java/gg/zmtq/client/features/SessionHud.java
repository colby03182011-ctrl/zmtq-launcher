package gg.zmtq.client.features;

import gg.zmtq.client.hud.GameInfo;

/** Time played since joining this world/server. */
public class SessionHud extends TextHud {
    private long joined = System.currentTimeMillis();
    public SessionHud() { super("session", "Session time", "How long you've been playing this session", false, 0.995, 0.07); }
    public void reset() { joined = System.currentTimeMillis(); }
    @Override protected String label() { return "SESSION"; }
    @Override protected String value(GameInfo g) {
        long s = (System.currentTimeMillis() - joined) / 1000;
        return s >= 3600 ? String.format("%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : String.format("%d:%02d", s / 60, s % 60);
    }
}
