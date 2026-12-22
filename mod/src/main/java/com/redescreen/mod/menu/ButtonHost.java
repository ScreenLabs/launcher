package com.redescreen.mod.menu;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;

/** A tela onde um botão do Screen mora: de lá vêm a escala, as texturas e a regra de quando ele acende. */
public interface ButtonHost {

    int scale();

    Textures textures();

    Font font();

    /**
     * Um botão acende com o mouse em cima, ou com o foco quando o jogador está
     * no teclado. Jogar tem o foco desde o início, e sem essa regra ficaria
     * aceso o tempo todo para quem usa o mouse.
     */
    boolean lit(AbstractWidget widget);

    /** Desenha um botão. Uma tela do Péricles já se protege inteira; uma tela do jogo precisa proteger o botão. */
    default void painting(Runnable paint) {
        paint.run();
    }
}
