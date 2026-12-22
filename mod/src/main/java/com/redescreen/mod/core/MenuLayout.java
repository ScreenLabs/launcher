package com.redescreen.mod.core;

import java.util.ArrayList;
import java.util.List;

/**
 * Onde fica cada peça do menu, em pixels de GUI. Só conta: quem desenha é a
 * tela. À esquerda, uma coluna com o logo, o botão de jogar e a lista; à
 * direita, em cima do chão, o jogador e o Péricles.
 *
 * @param pixel quantos pixels de GUI mede um pixel do Péricles e dos blocos do chão
 * @param rows  as opções da lista, de cima para baixo
 * @param skin  o boneco do jogador, ou {@code null} se a tela é estreita
 */
public record MenuLayout(
        Rect screen,
        int pixel,
        Rect ground,
        Rect logo,
        Rect play,
        List<Rect> rows,
        Rect skin,
        Rect slime,
        Rect footer) {

    /** A menor tela de GUI que o jogo usa. Abaixo disso (janela minimizada) a conta é feita como se fosse ela. */
    public static final int MIN_WIDTH = 320;

    public static final int MIN_HEIGHT = 240;

    public static final int ROWS = 5;

    /** Lado da arte do Péricles, em pixels dela. */
    public static final int SLIME = 32;

    /** Quanto da arte do Péricles é vazio embaixo dele. */
    private static final int SLIME_AIR = 3;

    /** Altura do topo do chão, onde as figuras pisam, em pixels da arte. */
    public static final int TURF = 5;

    public static MenuLayout compute(int width, int height) {
        int w = Math.max(width, MIN_WIDTH);
        int h = Math.max(height, MIN_HEIGHT);
        boolean narrow = w < 400;
        boolean roomy = w >= 560 && h >= 330;

        int pixel = roomy ? 3 : 2;
        boolean wide = !roomy && w >= 460 && h >= 260;
        int margin = narrow ? 14 : roomy ? Math.max(36, w / 16) : wide ? 26 : 22;
        int columnWidth = narrow ? 146 : roomy ? 200 : wide ? 170 : 158;
        int logoHeight = narrow ? 30 : roomy ? 58 : wide ? 44 : 36;
        int playHeight = roomy ? 46 : wide ? 40 : 36;
        int rowHeight = roomy ? 22 : wide ? 20 : 19;
        int gap = roomy ? 16 : wide ? 12 : 10;

        Rect screen = new Rect(0, 0, w, h);
        Rect footer = new Rect(margin, h - (roomy ? 20 : 14), w - margin * 2, 10);

        int listGap = roomy ? 8 : 5;
        int columnHeight = logoHeight + gap + playHeight + listGap + rowHeight * ROWS;
        int top = Math.max(8, (footer.y() - columnHeight) / 2);
        // O logo tem 854 por 256.
        Rect logo = new Rect(margin, top, logoHeight * 854 / 256, logoHeight);
        Rect play = new Rect(margin, logo.bottom() + gap, columnWidth, playHeight);
        List<Rect> rows = new ArrayList<>();
        for (int i = 0; i < ROWS; i++)
            rows.add(new Rect(margin, play.bottom() + listGap + i * rowHeight, columnWidth, rowHeight));

        int groundHeight = (TURF + 14) * pixel;
        Rect ground = new Rect(0, h - groundHeight, w, groundHeight);
        int feet = ground.y() + TURF * pixel * 3 / 5;

        int side = SLIME * pixel;
        int slimeTop = feet - side + SLIME_AIR * pixel;
        if (narrow) {
            Rect slime = new Rect(w - margin - side, slimeTop, side, side);

            return new MenuLayout(screen, pixel, ground, logo, play, List.copyOf(rows), null, slime, footer);
        }

        int skinHeight = roomy ? Math.min(230, feet - 60) : Math.min(wide ? 160 : 140, feet - 40);
        int skinWidth = skinHeight * 56 / 100;
        int right = w - margin - (roomy ? w / 24 : 4);
        Rect skin = new Rect(right - skinWidth, feet - skinHeight, skinWidth, skinHeight);
        Rect slime = new Rect(skin.x() - side + side / 10, slimeTop + pixel, side, side);

        return new MenuLayout(screen, pixel, ground, logo, play, List.copyOf(rows), skin, slime, footer);
    }

    /** Até onde o balão do Péricles pode ir para a esquerda sem cobrir a coluna. */
    public int bubbleRoom() {
        return slime.right() - play.right() - 8;
    }
}
