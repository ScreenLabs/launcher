package com.redescreen.mod.core;

import java.util.EnumMap;
import java.util.Map;

/** Um {@link MenuGuard} por recurso: o que falha fica desligado até o jogo reiniciar e os outros seguem. */
public final class Guards {

    private final Map<Feature, MenuGuard> guards = new EnumMap<>(Feature.class);

    public Guards() {
        for (Feature feature : Feature.values()) guards.put(feature, new MenuGuard());
    }

    public boolean active(Feature feature) {
        return guards.get(feature).active();
    }

    /** {@code true} só na primeira falha do recurso, que é a que vale registrar. */
    public synchronized boolean fail(Feature feature, String where, Throwable cause) {
        MenuGuard guard = guards.get(feature);
        if (!guard.active()) return false;

        guard.fail(where, cause);

        return true;
    }
}
