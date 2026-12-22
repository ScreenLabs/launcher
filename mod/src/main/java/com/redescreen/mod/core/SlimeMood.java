package com.redescreen.mod.core;

/** Os gestos do Péricles no menu, só em função do tempo: piscar, encolher com o mouse e pular no clique. */
public final class SlimeMood {

    /** {@code lift} é a altura do pulo e {@code squash} o quanto ele fica baixo, em frações da altura dele. */
    public record Pose(boolean blink, double lift, double squash) {
    }

    private static final long BLINK_EVERY_MS = 4000;

    private static final long BLINK_MS = 150;

    private static final long HOP_MS = 400;

    private static final double HOP_HEIGHT = 0.25;

    private static final double HOVER_SQUASH = 0.94;

    private final long born;

    private long pokedAt = Long.MIN_VALUE;

    public SlimeMood(long now) {
        born = now;
    }

    public void poke(long now) {
        pokedAt = now;
    }

    public Pose pose(long now, boolean hovered) {
        boolean blink = Math.floorMod(now - born, BLINK_EVERY_MS) >= BLINK_EVERY_MS - BLINK_MS;
        boolean hopping = pokedAt != Long.MIN_VALUE && now >= pokedAt && now - pokedAt < HOP_MS;
        double lift = hopping ? HOP_HEIGHT * Math.sin(Math.PI * (now - pokedAt) / HOP_MS) : 0;

        return new Pose(blink, lift, hovered && !hopping ? HOVER_SQUASH : 1);
    }
}
