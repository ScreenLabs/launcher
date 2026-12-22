package com.redescreen.mod.core;

/** A roda de atalhos: um anel em fatias, a primeira em cima e as outras no sentido do relógio. */
public final class Wheel {

    /** Lado do quadrado em que a roda é pintada, em pixels de GUI. */
    public static final int SIZE = 144;

    public static final int OUTER = 67;

    public static final int INNER = 27;

    /** A que distância do centro ficam os ícones. */
    public static final int ICONS = 47;

    /** Altura da placa com o nome, em cima da roda. */
    public static final int NAME_HEIGHT = 20;

    /** Quanto acima da mira ela fica, para não cobrir a armadura nem o nome do item na mão. */
    public static final int LIFT = 11;

    private static final double HALF_GAP = 1.5;

    private Wheel() {
    }

    /** A opção na direção de {@code (dx, dy)} a partir do centro, ou {@code -1} no buraco do meio, onde soltar a tecla desiste. */
    public static int pick(double dx, double dy, int count) {
        if (count <= 0 || Math.hypot(dx, dy) < INNER) return -1;

        double turn = Math.atan2(dx, -dy) / (Math.PI * 2);

        return Math.floorMod(Math.round(turn * count), count);
    }

    /** O deslocamento {x, y} do centro da roda até o centro da opção. */
    public static int[] spot(int index, int count, int radius) {
        double angle = Math.PI * 2 * index / count;

        return new int[] { (int) Math.round(Math.sin(angle) * radius), (int) Math.round(-Math.cos(angle) * radius) };
    }

    /** A fatia pintada no ponto {@code (dx, dy)}, ou {@code -1} no meio, fora e nas divisas. {@code grown} é o quanto ela cresce para fora. */
    public static int slice(double dx, double dy, int count, int grown) {
        double distance = Math.hypot(dx, dy);
        if (count <= 0 || distance < INNER || distance > OUTER + grown) return -1;
        if (count == 1) return 0;

        double turn = Math.atan2(dx, -dy) / (Math.PI * 2) * count;
        double toEdge = 0.5 - Math.abs(turn - Math.rint(turn));
        if (distance * Math.sin(Math.min(Math.PI / 2, toEdge * Math.PI * 2 / count)) < HALF_GAP) return -1;

        return Math.floorMod(Math.round(turn), count);
    }
}
