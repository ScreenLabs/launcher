package com.redescreen.mod.core.ui;

import com.redescreen.mod.core.proto.UiOpen.Hotspot;
import java.util.List;

/**
 * Onde uma tela do servidor fica na janela. Cabendo, fica centrada; mais alta que a janela,
 * começa no topo e rola.
 *
 * @param left x do canto da tela, em pixels de GUI
 * @param top y do topo da parte visível
 * @param viewHeight altura da parte visível
 * @param maxScroll quanto dá para rolar (0 quando cabe inteira)
 */
public record ScreenFit(int left, int top, int viewHeight, int maxScroll) {

    /** Espaço em cima quando há título. */
    public static final int TITLE_SPACE = 24;

    public static final int MARGIN = 8;

    public static ScreenFit of(int guiWidth, int guiHeight, int width, int height, boolean title) {
        int head = title ? TITLE_SPACE : MARGIN;
        int room = Math.max(0, guiHeight - head - MARGIN);
        int left = Math.max(0, (guiWidth - width) / 2);
        if (height <= room) {
            return new ScreenFit(left, head + (room - height) / 2, height, 0);
        }
        return new ScreenFit(left, head, room, height - room);
    }

    public int clamp(int scroll) {
        return Math.max(0, Math.min(maxScroll, scroll));
    }

    /**
     * Índice da área sob o mouse, ou -1. Só vale a parte visível: o que rolou para fora não
     * recebe clique.
     */
    public int hit(List<Hotspot> hotspots, double mouseX, double mouseY, int scroll) {
        if (mouseY < top || mouseY >= top + viewHeight) {
            return -1;
        }
        return hit(hotspots, mouseX - left, mouseY - top + scroll);
    }

    /** Índice da primeira área que contém o ponto (em coordenadas da tela), ou -1. */
    public static int hit(List<Hotspot> hotspots, double x, double y) {
        for (int i = 0; i < hotspots.size(); i++) {
            if (hotspots.get(i).contains(x, y)) {
                return i;
            }
        }
        return -1;
    }
}
