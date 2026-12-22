package com.redescreen.mod.core;

/** O RGB do HUD: em vez de uma cor parada, todas elas correndo pela tela numa onda. */
public final class Rainbow {

    /** No lugar de uma cor, pede a onda. Não se confunde com uma cor escolhida, que é sempre opaca. */
    public static final int RGB = 1;

    /** Lento de propósito: corre, mas não pisca. */
    public static final int CYCLE_MS = 6000;

    /** De quantos em quantos pixels de GUI a onda se repete. */
    private static final double WAVE = 140;

    private static final double SATURATION = 0.62;

    private Rainbow() {
    }

    /** A cor a pintar em {@code x}: a da onda agora, ou a própria {@code color} se ela não é {@link #RGB}. */
    public static int at(int color, long nowMs, int x) {
        if (color != RGB) return color;

        double hue = Math.floorMod(nowMs, (long) CYCLE_MS) / (double) CYCLE_MS - x / WAVE;

        return 0xFF000000 | channel(hue) << 16 | channel(hue - 1 / 3.0) << 8 | channel(hue - 2 / 3.0);
    }

    /** Quanto de uma das três luzes há nesse ponto do círculo de cores. */
    private static int channel(double hue) {
        double turn = hue - Math.floor(hue);
        double light = Math.clamp(Math.abs(turn * 6 - 3) - 1, 0.0, 1.0);

        return (int) Math.round(255 * (1 - SATURATION + SATURATION * light));
    }
}
