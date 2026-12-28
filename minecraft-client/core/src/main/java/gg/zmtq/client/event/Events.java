package gg.zmtq.client.event;

/** Events posted by the loader layer (Fabric now, Forge 1.8.9 later). */
public final class Events {
    private Events() {}

    /** Once per client tick (20/s). */
    public record ClientTick() {}

    /** Once per rendered frame, with the time since the previous frame. */
    public record Frame(long frameNanos) {}

    /** A keyboard key went down (GLFW key code), outside of text fields. */
    public record KeyDown(int key) {}

    /** A mouse button went down (0 = left, 1 = right). */
    public record MouseDown(int button, long nanoTime) {}

    public record WorldJoin(String serverAddress) {}

    public record WorldLeave() {}
}
