package gg.zmtq.client.feature;

public enum Category {
    HUD("HUD"),
    VISUAL("Visual"),
    PERFORMANCE("Performance"),
    UTILITY("Utility"),
    CLIENT("Client");

    public final String display;

    Category(String display) {
        this.display = display;
    }
}
