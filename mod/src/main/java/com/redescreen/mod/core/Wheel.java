package com.redescreen.mod.core;

/** A roda de atalhos: a primeira opção em cima e as outras no sentido do relógio. */
public final class Wheel {

    private static final int RADIUS = 84;

    private static final int SLOT_WIDTH = 72;

    private static final int SLOT_HEIGHT = 20;

    /** Perto do centro nada está escolhido: soltar a tecla ali desiste. */
    private static final double DEAD_ZONE = 18;

    private Wheel() {
    }

    /** A opção na direção de {@code (dx, dy)} a partir do centro, ou {@code -1}. */
    public static int pick(double dx, double dy, int count) {
        if (count <= 0 || Math.hypot(dx, dy) < DEAD_ZONE) return -1;

        double turn = Math.atan2(dx, -dy) / (Math.PI * 2);

        return Math.floorMod(Math.round(turn * count), count);
    }

    /** O deslocamento {x, y} do centro da roda até o centro da opção. */
    public static int[] spot(int index, int count, int radius) {
        double angle = Math.PI * 2 * index / count;

        return new int[] { (int) Math.round(Math.sin(angle) * radius), (int) Math.round(-Math.cos(angle) * radius) };
    }

    /** O botão da opção numa roda com o centro em {@code (x, y)}. */
    public static Rect slot(int index, int count, int x, int y) {
        int[] at = spot(index, count, RADIUS);

        return new Rect(x + at[0] - SLOT_WIDTH / 2, y + at[1] - SLOT_HEIGHT / 2, SLOT_WIDTH, SLOT_HEIGHT);
    }
}
