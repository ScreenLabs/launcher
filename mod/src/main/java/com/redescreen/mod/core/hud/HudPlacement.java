package com.redescreen.mod.core.hud;

import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings.Side;
import com.redescreen.mod.core.Settings.Spot;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;

/**
 * Onde uma peça do HUD fica na tela. O lugar guardado é a distância até o lado
 * mais perto, então ela continua no seu canto quando a janela, a escala ou o
 * tamanho da peça mudam.
 */
public final class HudPlacement {

    /** A folga até a borda da tela em que as peças grudam. */
    public static final int MARGIN = 4;

    /** A que distância de uma linha a peça gruda nela. */
    private static final int REACH = 4;

    /** Onde a peça parou e as linhas em que ela grudou, ou {@code null} se não grudou. */
    public record Snap(int x, int y, Integer guideX, Integer guideY) {
    }

    /** Uma posição em que a peça gruda e a linha que explica por quê. */
    private record Stop(int at, int guide) {
    }

    private HudPlacement() {
    }

    public static Rect place(Spot spot, int w, int h, int screenW, int screenH) {
        return new Rect(at(spot.h(), spot.dx(), screenW - w), at(spot.v(), spot.dy(), screenH - h), w, h);
    }

    private static int at(Side side, int offset, int room) {
        int free = Math.max(0, room);
        int at = switch (side) {
            case START -> offset;
            case MIDDLE -> free / 2 + offset;
            case END -> free - offset;
        };

        return Math.clamp(at, 0, free);
    }

    /** O contrário de {@link #place}: solta a peça em {@code (x, y)}, parando nas bordas. */
    public static Spot spot(boolean on, int x, int y, int w, int h, int screenW, int screenH) {
        int freeX = Math.max(0, screenW - w);
        int freeY = Math.max(0, screenH - h);
        int left = Math.clamp(x, 0, freeX);
        int top = Math.clamp(y, 0, freeY);
        Side sideX = side(left, freeX);
        Side sideY = side(top, freeY);

        return new Spot(on, sideX, offset(sideX, left, freeX), sideY, offset(sideY, top, freeY));
    }

    private static Side side(int at, int free) {
        if (at * 3 <= free) return Side.START;

        return at * 3 >= free * 2 ? Side.END : Side.MIDDLE;
    }

    private static int offset(Side side, int at, int free) {
        return switch (side) {
            case START -> at;
            case MIDDLE -> at - free / 2;
            case END -> free - at;
        };
    }

    /** Até que distância uma peça conta como empilhada na outra. */
    private static final int STACKED = 5;

    /**
     * Fecha o buraco das peças que agora não têm o que mostrar ({@code empty}): na metade de cima da
     * tela as empilhadas embaixo delas sobem, na de baixo as de cima descem. A ordem da lista não muda.
     */
    public static List<Rect> collapse(List<Rect> placed, Set<Integer> empty, int screenH) {
        int[] moved = new int[placed.size()];
        for (int hole : empty) {
            Rect gap = placed.get(hole);
            boolean up = gap.y() * 2 + gap.h() < screenH;
            int next = hole;
            while ((next = stacked(placed, next, up)) >= 0) moved[next] += up ? -(gap.h() + 1) : gap.h() + 1;
        }

        List<Rect> out = new ArrayList<>();
        for (int i = 0; i < moved.length; i++) {
            Rect piece = placed.get(i);
            out.add(moved[i] == 0 || empty.contains(i) ? piece : new Rect(piece.x(), piece.y() + moved[i], piece.w(), piece.h()));
        }

        return List.copyOf(out);
    }

    /** A peça logo embaixo ({@code below}) ou logo em cima desta, ou {@code -1}. */
    private static int stacked(List<Rect> placed, int index, boolean below) {
        Rect piece = placed.get(index);
        for (int i = 0; i < placed.size(); i++) {
            Rect other = placed.get(i);
            int distance = below ? other.y() - piece.bottom() : piece.y() - other.bottom();
            boolean over = other.x() < piece.right() && other.right() > piece.x();
            if (i != index && over && distance >= 0 && distance <= STACKED) return i;
        }

        return -1;
    }

    /** Menor tela em que as peças cabem todas no lugar em que começam. */
    private static final int CROWDED_WIDTH = 235;

    private static final int CROWDED_HEIGHT = 140;

    /** Quantos pixels da janela mede um pixel das peças numa miniatura de {@code w} por {@code h} pixels de GUI. */
    public static int previewPixel(int w, int h, int scale) {
        int pixel = Math.max(1, scale);
        while (pixel > 1 && (w * scale / pixel < CROWDED_WIDTH || h * scale / pixel < CROWDED_HEIGHT)) pixel--;

        return pixel;
    }

    /** Puxa a peça para a margem, o meio da tela ou o alinhamento com outra peça, se estiver perto. */
    public static Snap snap(Rect piece, List<Rect> others, int screenW, int screenH) {
        List<Stop> across = stops(piece.w(), screenW);
        List<Stop> down = stops(piece.h(), screenH);
        for (Rect other : others) {
            across.add(new Stop(other.x(), other.x()));
            across.add(new Stop(other.right() - piece.w(), other.right()));
            down.add(new Stop(other.y(), other.y()));
            down.add(new Stop(other.bottom() + 1, other.bottom()));
            down.add(new Stop(other.y() - piece.h() - 1, other.y()));
        }

        Stop x = nearest(across, piece.x());
        Stop y = nearest(down, piece.y());

        return new Snap(x == null ? piece.x() : x.at, y == null ? piece.y() : y.at, x == null ? null : (Integer) x.guide, y == null ? null : (Integer) y.guide);
    }

    private static List<Stop> stops(int size, int screen) {
        return new ArrayList<>(List.of(
                new Stop(MARGIN, MARGIN),
                new Stop((screen - size) / 2, screen / 2),
                new Stop(screen - MARGIN - size, screen - MARGIN)));
    }

    private static Stop nearest(List<Stop> stops, int at) {
        Stop best = null;
        for (Stop stop : stops) {
            int distance = Math.abs(stop.at - at);
            if (distance <= REACH && (best == null || distance < Math.abs(best.at - at))) best = stop;
        }

        return best;
    }
}
