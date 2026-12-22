package com.redescreen.mod.core;

/**
 * O zoom enquanto a tecla está pressionada. Entra e sai em {@link #EASE_MS}, a
 * partir de onde estiver, e o que a roda do mouse mudou vale só até soltar.
 */
public final class Zoom {

    private static final long EASE_MS = 120;

    private static final double WHEEL_STEP = 1.25;

    private boolean held;

    private double from = 1;

    private double to = 1;

    private long since;

    /** Chamado a todo momento com o estado da tecla; só a mudança faz diferença. */
    public void hold(boolean held, double start, long now) {
        if (held == this.held) return;

        this.held = held;
        aim(held ? start : 1, now);
    }

    /** A roda do mouse. {@code true} se o zoom usou o movimento, e a barra de itens não deve mudar. */
    public boolean scroll(double delta, long now) {
        if (!held) return false;
        if (delta == 0) return true;

        double next = delta > 0 ? to * WHEEL_STEP : to / WHEEL_STEP;
        aim(Math.max(Settings.MIN_ZOOM, Math.min(Settings.MAX_ZOOM, next)), now);

        return true;
    }

    private void aim(double target, long now) {
        from = factor(now);
        to = target;
        since = now;
    }

    /** Quantas vezes mais perto; 1 é a visão normal. */
    public double factor(long now) {
        double done = Math.max(0, Math.min(1, (double) (now - since) / EASE_MS));

        return from + (to - from) * done;
    }
}
