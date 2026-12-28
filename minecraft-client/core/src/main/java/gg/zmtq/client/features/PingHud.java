package gg.zmtq.client.features;

import gg.zmtq.client.hud.GameInfo;

public class PingHud extends TextHud {
    public PingHud() { super("ping", "Ping", "Latency to the server", true, 0.005, 0.07); }
    @Override protected String label() { return "PING"; }
    @Override protected String value(GameInfo g) { return g.ping() < 0 ? "--" : g.ping() + " ms"; }
    @Override public boolean visible(GameInfo g) { return g.serverAddress() != null && !g.serverAddress().isEmpty(); }
}
