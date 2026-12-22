package com.redescreen.mod.core.hud;

import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings.Spot;

/**
 * Onde uma peça do HUD fica na tela. O lugar guardado é uma fração do espaço
 * que sobra (tela menos peça), então ela continua inteira na tela quando a
 * janela, a escala ou o tamanho da peça mudam.
 */
public final class HudPlacement {

    private HudPlacement() {
    }

    public static Rect place(Spot spot, int w, int h, int screenW, int screenH) {
        int x = (int) Math.round(spot.x() * Math.max(0, screenW - w));
        int y = (int) Math.round(spot.y() * Math.max(0, screenH - h));

        return new Rect(x, y, w, h);
    }

    /** O contrário de {@link #place}: solta a peça em {@code (x, y)}, parando nas bordas. */
    public static Spot spot(boolean on, int x, int y, int w, int h, int screenW, int screenH) {
        return new Spot(on, fraction(x, screenW - w), fraction(y, screenH - h));
    }

    private static double fraction(int at, int room) {
        return room <= 0 ? 0 : (double) at / room;
    }
}
