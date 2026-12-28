package gg.zmtq.client.features;

import gg.zmtq.client.config.BoolSetting;
import gg.zmtq.client.hud.GameInfo;
import java.time.LocalTime;
import java.time.format.DateTimeFormatter;

public class ClockHud extends TextHud {
    public final BoolSetting twentyFour;
    public ClockHud() {
        super("clock", "Clock", "Real-world time", false, 0.995, 0.01);
        twentyFour = add(new BoolSetting("24h", "24-hour clock", "Use 24-hour time", false));
    }
    @Override protected String label() { return "TIME"; }
    @Override protected String value(GameInfo g) {
        return LocalTime.now().format(DateTimeFormatter.ofPattern(twentyFour.on() ? "HH:mm" : "h:mm a"));
    }
}
