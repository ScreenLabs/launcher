package com.redescreen.mod.core;

import java.util.List;

/**
 * Onde fica cada peça do menu, em pixels de GUI. Só conta: quem desenha é a
 * tela. O cabeçalho e o rodapé ficam nas bordas da folha; o miolo (cartão,
 * skin e botões) fica centrado e para de crescer em telas grandes.
 */
public record MenuLayout(
        Rect screen,
        Rect sheet,
        Rect logo,
        Rect hero,
        Rect title,
        Rect stats,
        Rect play,
        Rect panel,
        Rect slime,
        Rect skin,
        List<Rect> buttons,
        Rect footer,
        boolean compact) {

    /** A menor tela de GUI que o jogo usa. Abaixo disso (janela minimizada) a conta é feita como se fosse ela. */
    public static final int MIN_WIDTH = 320;

    public static final int MIN_HEIGHT = 240;

    private static final int MAX_MIDDLE_WIDTH = 640;

    private static final int MAX_MIDDLE_HEIGHT = 300;

    public static MenuLayout compute(int width, int height) {
        int w = Math.max(width, MIN_WIDTH);
        int h = Math.max(height, MIN_HEIGHT);
        boolean compact = w < 420 || h < 260;

        int margin = clamp(Math.min(w, h) / 40, 4, 10);
        Rect screen = new Rect(0, 0, w, h);
        Rect sheet = screen.inset(margin);

        int pad = compact ? 8 : clamp(sheet.w() / 40, 10, 18);
        int gap = compact ? 6 : 10;
        Rect inner = sheet.inset(pad);

        int logoHeight = compact ? 16 : 22;
        Rect footer = new Rect(inner.x(), inner.bottom() - 10, inner.w(), 10);

        int top = inner.y() + logoHeight + gap;
        int available = footer.y() - gap - top;
        int middleWidth = Math.min(inner.w(), MAX_MIDDLE_WIDTH);
        int middleHeight = Math.min(available, MAX_MIDDLE_HEIGHT);
        int left = inner.x() + (inner.w() - middleWidth) / 2;
        int middleTop = top + (available - middleHeight) / 2;
        Rect logo = new Rect(left, middleTop - gap - logoHeight, compact ? 52 : 72, logoHeight);

        List<Rect> buttons = compact
                ? grid(left, middleTop + middleHeight - 40, middleWidth, 2, 18, 4)
                : grid(left, middleTop + middleHeight - 20, middleWidth, 4, 20, 6);
        int heroHeight = buttons.get(0).y() - gap - middleTop;

        Rect skin = null;
        int heroWidth = middleWidth;
        if (!compact) {
            int skinWidth = clamp(middleWidth * 28 / 100, 110, 170);
            heroWidth = middleWidth - skinWidth - gap;
            skin = new Rect(left + heroWidth + gap, middleTop, skinWidth, heroHeight);
        }
        Rect hero = new Rect(left, middleTop, heroWidth, heroHeight);

        int playHeight = compact ? 20 : 22;
        Rect title = new Rect(hero.x(), hero.y(), hero.w(), compact ? 12 : 14);
        Rect singleplayer = buttons.get(0);
        Rect play = new Rect(singleplayer.x(), hero.bottom() - playHeight, singleplayer.w(), playHeight);
        Rect stats = new Rect(play.x(), play.y() - 16, play.w(), 11);

        // O painel fica ao lado de Jogar, na coluna do segundo botão; o slime, no canto do cartão, sobre o chão.
        Rect second = buttons.get(1);
        Rect panel = new Rect(second.x(), play.y(), second.w(), playHeight);
        int side = !compact && w >= 640 ? 64 : 32;
        int ground = compact ? play.y() - 6 : hero.bottom();
        Rect slime = new Rect(hero.right() - side, ground - side, side, side);

        return new MenuLayout(screen, sheet, logo, hero, title, stats, play, panel, slime, skin, buttons, footer, compact);
    }

    /** Quatro botões em {@code columns} colunas, a partir de {@code (x, y)}. */
    private static List<Rect> grid(int x, int y, int width, int columns, int height, int gap) {
        int room = width - gap * (columns - 1);
        // A primeira coluna também precisa acomodar o texto de jogar.
        int first = Math.max(110, room / columns);
        Rect[] out = new Rect[4];

        for (int i = 0; i < 4; i++) {
            int column = i % columns;
            int start = column == 0 ? 0 : first + (room - first) * (column - 1) / (columns - 1);
            int cellX = x + start + gap * column;
            int cellWidth = first + (room - first) * column / (columns - 1) - start;

            out[i] = new Rect(cellX, y + (i / columns) * (height + gap), cellWidth, height);
        }

        return List.of(out);
    }

    private static int clamp(int value, int min, int max) {
        return Math.max(min, Math.min(max, value));
    }
}
