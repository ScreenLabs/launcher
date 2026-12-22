package com.redescreen.mod.core;

/**
 * O zoom enquanto a tecla está pressionada. Entra e sai em {@link #EASE_MS}, a
 * partir de onde estiver, e o que a roda do mouse mudou vale só até soltar.
 */
public final class Zoom {

    private static final long EASE_MS = 120;

    /** Por quanto tempo a força aparece na tela depois de um giro da roda. */
    public static final long TOLD_MS = 1200;

    private static final double WHEEL_STEP = 1.25;

    private boolean held;

    private double from = 1;

    private double to = 1;

    private long since;

    /** Quando a roda girou por último com a tecla apertada, ou -1. */
    private long scrolled = -1;

    /** Chamado a todo momento com o estado da tecla; só a mudança faz diferença. */
    public void hold(boolean held, double start, long now) {
        if (held == this.held) return;

        this.held = held;
        scrolled = -1;
        aim(held ? start : 1, now);
    }

    /** A roda do mouse. {@code true} se o zoom usou o movimento, e a barra de itens não deve mudar. */
    public boolean scroll(double delta, long now) {
        if (!held) return false;
        if (delta == 0) return true;

        double next = delta > 0 ? to * WHEEL_STEP : to / WHEEL_STEP;
        scrolled = now;
        aim(Math.max(Settings.MIN_ZOOM, Math.min(Settings.MAX_ZOOM, next)), now);

        return true;
    }

    /** A força a mostrar na tela, ou vazio. */
    public String told(long now) {
        return scrolled < 0 || now - scrolled >= TOLD_MS ? "" : text(to);
    }

    /** {@code 4x}, ou {@code 2,5x} quando não é inteiro. */
    public static String text(double factor) {
        long tenths = Math.round(factor * 10);

        return tenths / 10 + (tenths % 10 == 0 ? "" : "," + tenths % 10) + "x";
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
