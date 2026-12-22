package com.redescreen.mod.core;

import java.util.ArrayList;
import java.util.List;

/**
 * Onde fica cada peça do painel do Péricles, em pixels de GUI. Com espaço são
 * quatro cartões, o do HUD com uma miniatura da tela; numa janela pequena vira
 * uma lista. As listas seguem a ordem HUD, zoom, aviso de chat e atalhos.
 *
 * @param names   onde vai o ícone e o nome de cada recurso
 * @param hints   onde vai a dica de cada recurso
 * @param preview a miniatura da tela, ou {@code null} na lista
 * @param sample  o exemplo do aviso de chat, ou {@code null} na lista
 * @param shortcuts os ícones da roda, ou {@code null} na lista
 */
public record PanelLayout(
        Rect sheet,
        Rect slime,
        Rect title,
        Rect keys,
        Rect arrange,
        Rect done,
        List<Rect> cards,
        List<Rect> names,
        List<Rect> hints,
        List<Rect> toggles,
        Rect preview,
        List<Rect> chips,
        Rect slider,
        Rect factor,
        Rect sample,
        Rect sound,
        Rect shortcuts,
        Rect edit) {

    public static final int TOGGLE_WIDTH = 28;

    public static final int TOGGLE_HEIGHT = 14;

    private static final int GAP = 5;

    private static final int CHIP = 15;

    private static final int BUTTON = 19;

    private static final int FACTOR = 24;

    private static final int SOUND = 46;

    private static final int EDIT = 50;

    public static PanelLayout compute(int width, int height) {
        int w = Math.max(width, MenuLayout.MIN_WIDTH);
        int h = Math.max(height, MenuLayout.MIN_HEIGHT);

        return w >= 400 ? cards(w, h) : list(w, h);
    }

    private static PanelLayout cards(int w, int h) {
        int sheetWidth = Math.min(w - 20, 500);
        int sheetHeight = Math.min(h - 22, 290);
        boolean roomy = sheetHeight >= 260;
        int pad = roomy ? 10 : 7;
        Rect sheet = new Rect((w - sheetWidth) / 2, (h - sheetHeight) / 2 + 4, sheetWidth, sheetHeight);
        int x = sheet.x() + pad;
        int inner = sheet.w() - pad * 2;

        // O Péricles espia por cima da borda da folha.
        Rect slime = new Rect(x - 2, sheet.y() - 10, 32, 32);
        Rect head = new Rect(x, sheet.y() + (roomy ? 8 : 5), inner, BUTTON);
        Rect done = new Rect(head.right() - 62, head.y(), 62, BUTTON);
        Rect keys = new Rect(done.x() - GAP - 78, head.y(), 78, BUTTON);
        Rect title = new Rect(slime.right() + 5, head.y(), keys.x() - slime.right() - 10, BUTTON);

        int top = head.bottom() + (roomy ? 8 : 5);
        int tall = sheet.bottom() - pad - top;
        int left = (inner - GAP) * 54 / 100;
        Rect hud = new Rect(x, top, left, tall);
        List<Rect> cards = new ArrayList<>(List.of(hud));
        int room = tall - GAP * 2;
        for (int i = 0; i < 3; i++) {
            int from = room * i / 3;
            cards.add(new Rect(hud.right() + GAP, top + from + GAP * i, inner - left - GAP, room * (i + 1) / 3 - from));
        }

        int edge = roomy ? 8 : 6;
        List<Rect> names = new ArrayList<>();
        List<Rect> hints = new ArrayList<>();
        List<Rect> toggles = new ArrayList<>();
        for (Rect card : cards) {
            Rect toggle = new Rect(card.right() - edge - TOGGLE_WIDTH, card.y() + edge, TOGGLE_WIDTH, TOGGLE_HEIGHT);
            Rect name = new Rect(card.x() + edge, card.y() + edge, toggle.x() - card.x() - edge - 4, TOGGLE_HEIGHT);

            toggles.add(toggle);
            names.add(name);
            hints.add(new Rect(name.x(), name.bottom() + (roomy ? 5 : 2), card.w() - edge * 2, 12));
        }

        Rect hudInner = new Rect(hud.x() + edge, hud.y(), hud.w() - edge * 2, hud.h());
        int chipsTop = hud.bottom() - edge - CHIP * 2 - 3;
        List<Rect> chips = new ArrayList<>();
        for (int i = 0; i < 6; i++) chips.add(cell(hudInner.x(), chipsTop + i / 3 * (CHIP + 3), hudInner.w(), CHIP, i % 3, 3));
        int previewTop = hints.get(0).bottom() + 3;
        Rect preview = new Rect(hudInner.x(), previewTop, hudInner.w(), chipsTop - 5 - previewTop);
        Rect arrange = new Rect(preview.x() + 4, preview.bottom() - 21, 72, 17);

        Rect zoom = foot(cards.get(1), edge, 12);
        Rect factor = new Rect(zoom.right() - FACTOR, zoom.y(), FACTOR, zoom.h());
        Rect slider = new Rect(zoom.x(), zoom.y(), zoom.w() - FACTOR - 4, zoom.h());
        Rect chat = foot(cards.get(2), edge, CHIP);
        Rect sound = new Rect(chat.right() - SOUND, chat.y(), SOUND, CHIP);
        Rect sample = new Rect(chat.x(), chat.y(), chat.w() - SOUND - 4, CHIP);
        Rect wheel = foot(cards.get(3), edge, 16);
        Rect edit = new Rect(wheel.right() - EDIT, wheel.y(), EDIT, wheel.h());
        Rect shortcuts = new Rect(wheel.x(), wheel.y(), wheel.w() - EDIT - 4, wheel.h());

        return new PanelLayout(sheet, slime, title, keys, arrange, done, List.copyOf(cards), List.copyOf(names), List.copyOf(hints),
                List.copyOf(toggles), preview, List.copyOf(chips), slider, factor, sample, sound, shortcuts, edit);
    }

    /** A última linha de um cartão. */
    private static Rect foot(Rect card, int edge, int height) {
        return new Rect(card.x() + edge, card.bottom() - edge - height, card.w() - edge * 2, height);
    }

    private static PanelLayout list(int w, int h) {
        int pad = 7;
        int row = 29;
        int sheetHeight = 6 + BUTTON + 4 + (row + 2) * 4 + (CHIP + 3) * 2 + 5 + BUTTON + pad;
        Rect sheet = new Rect((w - 306) / 2, (h - sheetHeight) / 2 + 4, 306, sheetHeight);
        int x = sheet.x() + pad;
        int inner = sheet.w() - pad * 2;

        Rect slime = new Rect(x - 2, sheet.y() - 10, 32, 32);
        Rect title = new Rect(slime.right() + 5, sheet.y() + 6, inner - 40, BUTTON);
        int y = title.bottom() + 4;
        List<Rect> cards = new ArrayList<>();
        List<Rect> names = new ArrayList<>();
        List<Rect> hints = new ArrayList<>();
        List<Rect> toggles = new ArrayList<>();
        List<Rect> chips = new ArrayList<>();
        for (int i = 0; i < 4; i++) {
            Rect card = new Rect(x, y, inner, i == 0 ? row + (CHIP + 3) * 2 : row);
            Rect toggle = new Rect(card.right() - 5 - TOGGLE_WIDTH, card.y() + (row - TOGGLE_HEIGHT) / 2, TOGGLE_WIDTH, TOGGLE_HEIGHT);

            cards.add(card);
            toggles.add(toggle);
            names.add(new Rect(card.x() + 5, card.y() + 3, 150, 12));
            hints.add(new Rect(card.x() + 5, card.y() + 15, 150, 12));
            if (i == 0) {
                for (int chip = 0; chip < 6; chip++)
                    chips.add(cell(card.x() + 5, card.y() + row + chip / 3 * (CHIP + 3), card.w() - 10, CHIP, chip % 3, 3));
            }
            y = card.bottom() + 2;
        }

        Rect zoomToggle = toggles.get(1);
        Rect factor = new Rect(zoomToggle.x() - 4 - FACTOR, zoomToggle.y() + 1, FACTOR, 12);
        Rect slider = new Rect(factor.x() - 4 - 60, factor.y(), 60, 12);
        Rect sound = new Rect(toggles.get(2).x() - 6 - SOUND, toggles.get(2).y(), SOUND, CHIP);
        Rect edit = new Rect(toggles.get(3).x() - 6 - EDIT, toggles.get(3).y() - 1, EDIT, 16);
        y += 3;

        return new PanelLayout(sheet, slime, title, cell(x, y, inner, BUTTON, 0, 3), cell(x, y, inner, BUTTON, 1, 3), cell(x, y, inner, BUTTON, 2, 3),
                List.copyOf(cards), List.copyOf(names), List.copyOf(hints), List.copyOf(toggles), null, List.copyOf(chips), slider, factor, null, sound, null, edit);
    }

    private static Rect cell(int x, int y, int width, int height, int column, int columns) {
        int gap = 3;
        int room = width - gap * (columns - 1);
        int start = room * column / columns;

        return new Rect(x + start + gap * column, y, room * (column + 1) / columns - start, height);
    }
}
