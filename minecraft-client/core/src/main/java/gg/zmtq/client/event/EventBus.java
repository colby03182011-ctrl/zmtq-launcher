package gg.zmtq.client.event;

import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.function.Consumer;

/**
 * Small synchronous event bus. Features subscribe to the events they need, so
 * a disabled feature costs nothing per frame (it simply isn't called).
 */
public final class EventBus {
    private final Map<Class<?>, List<Consumer<Object>>> handlers = new ConcurrentHashMap<>();

    @SuppressWarnings("unchecked")
    public <E> Subscription subscribe(Class<E> type, Consumer<? super E> handler) {
        Consumer<Object> h = (Consumer<Object>) handler;
        handlers.computeIfAbsent(type, k -> new CopyOnWriteArrayList<>()).add(h);
        return () -> {
            List<Consumer<Object>> l = handlers.get(type);
            if (l != null) l.remove(h);
        };
    }

    /** Dispatch to handlers of exactly this type. One bad handler can't break the others. */
    public void post(Object event) {
        List<Consumer<Object>> l = handlers.get(event.getClass());
        if (l == null) return;
        for (Consumer<Object> h : l) {
            try {
                h.accept(event);
            } catch (RuntimeException ex) {
                System.err.println("[Zmtq] event handler failed: " + ex);
            }
        }
    }

    public int handlerCount(Class<?> type) {
        List<Consumer<Object>> l = handlers.get(type);
        return l == null ? 0 : l.size();
    }

    @FunctionalInterface
    public interface Subscription {
        void cancel();
    }
}
