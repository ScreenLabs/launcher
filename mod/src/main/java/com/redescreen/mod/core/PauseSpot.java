package com.redescreen.mod.core;

import java.util.List;

/** Onde entra o botão do Péricles no menu do Esc, sem cobrir nada que o jogo, o servidor ou outro mod pôs lá. */
public final class PauseSpot {

    private static final int WIDTH = 204;

    private static final int HEIGHT = 20;

    private static final int GAP = 4;

    private static final int CORNER = 112;

    private PauseSpot() {
    }

    /** Embaixo da coluna de botões ou, sem espaço, no primeiro canto livre; {@code null} se não cabe em lugar nenhum. */
    public static Rect place(List<Rect> taken, int width, int height) {
        int x = (width - WIDTH) / 2;
        Rect column = new Rect(x, 0, WIDTH, height);
        int below = GAP + taken.stream().filter(column::intersects).mapToInt(Rect::bottom).max().orElse(height / 2);

        int right = width - CORNER - GAP;
        int bottom = height - HEIGHT - GAP;
        List<Rect> spots = List.of(
                new Rect(x, below, WIDTH, HEIGHT),
                new Rect(GAP, GAP, CORNER, HEIGHT),
                new Rect(right, GAP, CORNER, HEIGHT),
                new Rect(GAP, bottom, CORNER, HEIGHT),
                new Rect(right, bottom, CORNER, HEIGHT));
        Rect screen = new Rect(0, 0, width, height);

        return spots.stream()
                .filter(spot -> screen.contains(spot) && taken.stream().noneMatch(spot::intersects))
                .findFirst().orElse(null);
    }
}
