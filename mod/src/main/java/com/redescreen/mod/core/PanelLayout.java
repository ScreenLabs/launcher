package com.redescreen.mod.core;

import java.util.ArrayList;
import java.util.List;

/**
 * Onde fica cada peça do painel do Péricles, em pixels de GUI. As linhas são,
 * na ordem, HUD, zoom, aviso de chat e atalhos; os chips são as peças do HUD e
 * ficam logo abaixo da primeira.
 */
public record PanelLayout(
        Rect card,
        Rect title,
        List<Rect> rows,
        List<Rect> chips,
        Rect less,
        Rect factor,
        Rect more,
        Rect sound,
        Rect keys,
        Rect arrange,
        Rect done) {

    private static final int MAX_WIDTH = 400;

    private static final int PAD = 10;

    private static final int GAP = 4;

    private static final int TITLE = 14;

    private static final int ROW = 26;

    private static final int CHIP = 15;

    /** Com menos que isso "Coordenadas" não cabe, e os chips vão para duas linhas. */
    private static final int CHIP_WIDTH = 58;

    private static final int BUTTON = 18;

    private static final int SWITCH_WIDTH = 28;

    private static final int SWITCH_HEIGHT = 14;

    private static final int STEP = 16;

    public static PanelLayout compute(int width, int height) {
        int w = Math.max(width, MenuLayout.MIN_WIDTH);
        int h = Math.max(height, MenuLayout.MIN_HEIGHT);

        int cardWidth = Math.min(MAX_WIDTH, w - 16);
        int inner = cardWidth - PAD * 2;
        int columns = (inner - GAP * 5) / 6 >= CHIP_WIDTH ? 6 : 3;
        int chipRows = 6 / columns;
        int cardHeight = PAD * 2 + TITLE + GAP + ROW * 4 + chipRows * (CHIP + GAP) + GAP + BUTTON;
        Rect card = new Rect((w - cardWidth) / 2, (h - cardHeight) / 2, cardWidth, cardHeight);

        int x = card.x() + PAD;
        Rect title = new Rect(x, card.y() + PAD, inner, TITLE);
        int y = title.bottom() + GAP;
        List<Rect> rows = new ArrayList<>();
        List<Rect> chips = new ArrayList<>();
        for (int row = 0; row < 4; row++) {
            rows.add(new Rect(x, y, inner, ROW));
            y += ROW;
            if (row > 0) continue;

            for (int i = 0; i < 6; i++) chips.add(cell(x, y + i / columns * (CHIP + GAP), inner, CHIP, i % columns, columns));
            y += chipRows * (CHIP + GAP);
        }

        y += GAP;
        Rect zoomSwitch = toggle(rows.get(1));
        Rect more = new Rect(zoomSwitch.x() - 8 - STEP, middle(rows.get(1), STEP), STEP, STEP);
        Rect factor = new Rect(more.x() - 30, more.y(), 30, STEP);
        Rect less = new Rect(factor.x() - STEP, more.y(), STEP, STEP);
        Rect sound = new Rect(toggle(rows.get(2)).x() - 8 - 40, middle(rows.get(2), CHIP), 40, CHIP);

        return new PanelLayout(card, title, List.copyOf(rows), List.copyOf(chips), less, factor, more, sound,
                cell(x, y, inner, BUTTON, 0, 3), cell(x, y, inner, BUTTON, 1, 3), cell(x, y, inner, BUTTON, 2, 3));
    }

    /** O interruptor da linha {@code row}. */
    public Rect toggle(int row) {
        return toggle(rows.get(row));
    }

    private static Rect toggle(Rect row) {
        return new Rect(row.right() - SWITCH_WIDTH, middle(row, SWITCH_HEIGHT), SWITCH_WIDTH, SWITCH_HEIGHT);
    }

    private static int middle(Rect row, int height) {
        return row.y() + (row.h() - height) / 2;
    }

    private static Rect cell(int x, int y, int width, int height, int column, int columns) {
        int room = width - GAP * (columns - 1);
        int start = room * column / columns;

        return new Rect(x + start + GAP * column, y, room * (column + 1) / columns - start, height);
    }
}
