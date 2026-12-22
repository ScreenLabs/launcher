package com.redescreen.mod.core;

/** Os gestos do Péricles, só em função do tempo e do mouse. As medidas são em pixels da arte dele. */
public final class SlimeMood {

    /** Os quadros da arte, na ordem em que estão nela. */
    public enum Face {
        OPEN, BLINK, LEFT, RIGHT, UP, DOWN, HAPPY
    }

    /** {@code lift} é a altura do pulo e {@code squash} o quanto ele se achata. */
    public record Pose(Face face, int lift, int squash, boolean asleep) {
    }

    private static final long BLINK_EVERY_MS = 4000;

    private static final long BLINK_MS = 150;

    private static final long HOP_MS = 400;

    private static final long HAPPY_MS = 1200;

    private static final int HOP_HEIGHT = 8;

    private static final int CHEER_HEIGHT = 4;

    private static final long BREATH_MS = 1800;

    private static final long SLEEP_AFTER_MS = 60_000;

    /** O mouse em cima dele: ele olha para frente. */
    private static final double NEAR = 24;

    private final long born;

    private long pokedAt = Long.MIN_VALUE;

    private long movedAt;

    private double lastX = Double.NaN;

    private double lastY = Double.NaN;

    public SlimeMood(long now) {
        born = now;
        movedAt = now;
    }

    public void poke(long now) {
        pokedAt = now;
        movedAt = now;
    }

    /** {@code (dx, dy)} vai dele até o mouse; {@code cheering} é quando o jogador está para entrar no servidor. */
    public Pose pose(long now, double dx, double dy, boolean cheering) {
        boolean moved = !Double.isNaN(lastX) && (dx != lastX || dy != lastY);
        if (moved || cheering) movedAt = now;
        lastX = dx;
        lastY = dy;

        boolean asleep = now - movedAt >= SLEEP_AFTER_MS;
        boolean poked = pokedAt != Long.MIN_VALUE && now >= pokedAt && now - pokedAt < HAPPY_MS;
        int lift = 0;
        if (poked && now - pokedAt < HOP_MS) lift = hop(now - pokedAt, HOP_HEIGHT);
        else if (cheering) lift = hop(Math.floorMod(now - born, HOP_MS), CHEER_HEIGHT);

        long breath = asleep ? BREATH_MS * 2 : BREATH_MS;
        int squash = lift == 0 && Math.floorMod(now - born, breath) >= breath / 2 ? 1 : 0;

        return new Pose(face(now, dx, dy, asleep, poked || cheering), lift, squash, asleep);
    }

    private static int hop(long since, int height) {
        return (int) Math.round(height * Math.sin(Math.PI * since / HOP_MS));
    }

    private Face face(long now, double dx, double dy, boolean asleep, boolean happy) {
        if (happy) return Face.HAPPY;
        if (asleep || Math.floorMod(now - born, BLINK_EVERY_MS) >= BLINK_EVERY_MS - BLINK_MS) return Face.BLINK;
        if (Math.hypot(dx, dy) < NEAR) return Face.OPEN;
        if (Math.abs(dx) > Math.abs(dy)) return dx < 0 ? Face.LEFT : Face.RIGHT;

        return dy < 0 ? Face.UP : Face.DOWN;
    }
}
