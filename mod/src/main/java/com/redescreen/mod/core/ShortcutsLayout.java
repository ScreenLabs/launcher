package com.redescreen.mod.core;

/**
 * Onde fica cada peça da tela que edita a roda de atalhos, em pixels de GUI: a
 * roda à esquerda e, à direita, o nome, o comando e o ícone da opção escolhida.
 */
public record ShortcutsLayout(
        Rect sheet,
        Rect slime,
        Rect title,
        Rect key,
        Rect wheel,
        Rect remove,
        Rect add,
        Rect nameLabel,
        Rect name,
        Rect commandLabel,
        Rect command,
        Rect iconLabel,
        Rect search,
        Rect grid,
        int columns,
        int rows,
        Rect reset,
        Rect hint,
        Rect done) {

    /** Lado de cada item da grade. */
    public static final int CELL = 18;

    /** A barra de rolagem à direita da grade. */
    public static final int BAR = 5;

    private static final int PAD = 7;

    private static final int GAP = 9;

    private static final int BUTTON = 19;

    private static final int LABEL = 11;

    private static final int BOX = 16;

    public static ShortcutsLayout compute(int width, int height) {
        int w = Math.max(width, MenuLayout.MIN_WIDTH);
        int h = Math.max(height, MenuLayout.MIN_HEIGHT);
        int sheetHeight = Math.min(h - 14, 290);
        int sheetWidth = Math.min(w - 12, 460);
        Rect sheet = new Rect((w - sheetWidth) / 2, (h - sheetHeight) / 2 + 5, sheetWidth, sheetHeight);
        int x = sheet.x() + PAD;
        int right = sheet.right() - PAD;

        Rect slime = new Rect(x - 2, sheet.y() - 10, 32, 32);
        Rect title = new Rect(slime.right() + 5, sheet.y() + 5, 54, BUTTON);
        Rect key = new Rect(title.right() + 5, title.y() + 6, right - title.right() - 5, 12);

        int top = title.bottom() + 4;
        Rect done = new Rect(right - 62, sheet.bottom() - PAD - BUTTON, 62, BUTTON);
        Rect reset = new Rect(x, done.y(), 100, BUTTON);
        Rect hint = new Rect(reset.right() + 6, done.y(), done.x() - reset.right() - 12, BUTTON);
        int bottom = done.y() - 5;

        // A roda e os dois botões dela ficam juntos no meio da altura que sobra.
        int spare = bottom - top - Wheel.SIZE - 2 - BOX;
        Rect wheel = new Rect(x, top + spare / 2, Wheel.SIZE, Wheel.SIZE);
        Rect remove = new Rect(x, wheel.bottom() + 2, 62, BOX);
        Rect add = new Rect(remove.right() + 3, remove.y(), Wheel.SIZE - 65, BOX);

        int column = wheel.right() + GAP;
        int room = right - column;
        int columns = (room - BAR) / CELL;
        int left = bottom - top - (LABEL + BOX) * 3 - 9;
        int rows = left / CELL;
        // O que não dá mais uma fileira de itens vira respiro entre as partes.
        int gap = 3 + Math.min(4, left % CELL / 3);
        Rect nameLabel = new Rect(column, top, room, LABEL);
        Rect name = new Rect(column, nameLabel.bottom(), room, BOX);
        Rect commandLabel = new Rect(column, name.bottom() + gap, room, LABEL);
        Rect command = new Rect(column, commandLabel.bottom(), room, BOX);
        Rect iconLabel = new Rect(column, command.bottom() + gap, room, LABEL);
        Rect search = new Rect(column, iconLabel.bottom(), room, BOX);
        Rect grid = new Rect(column, search.bottom() + gap, room, rows * CELL);

        return new ShortcutsLayout(sheet, slime, title, key, wheel, remove, add, nameLabel, name, commandLabel, command, iconLabel, search, grid,
                columns, rows, reset, hint, done);
    }

    /** Qual item da grade está no ponto, contando da primeira linha visível, ou {@code -1}. */
    public int cell(double x, double y) {
        if (!grid.contains(x, y) || x >= grid.x() + columns * CELL) return -1;

        return (int) (y - grid.y()) / CELL * columns + (int) (x - grid.x()) / CELL;
    }
}
