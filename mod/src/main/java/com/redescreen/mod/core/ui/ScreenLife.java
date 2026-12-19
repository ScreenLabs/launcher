package com.redescreen.mod.core.ui;

/**
 * Se uma tela do servidor ainda vale. Depois que o servidor sabe que ela fechou (porque o
 * jogador a fechou ou porque ele mesmo mandou fechar), a sessão lá acabou: se o jogo mostrar a
 * mesma tela de novo (uma dialog que estava por cima devolve a tela de baixo ao fechar), ela não
 * pode ficar, porque nenhum botão dela responderia mais.
 */
public final class ScreenLife {

    private boolean over;

    /** O servidor já sabe que esta tela fechou. */
    public boolean over() {
        return over;
    }

    /** Vai fechar: {@code true} só na primeira vez, quando o servidor ainda precisa ser avisado. */
    public boolean tellClosed() {
        if (over) return false;

        over = true;
        return true;
    }

    /** O servidor mandou fechar: ele já sabe, nada volta. */
    public void closedByServer() {
        over = true;
    }

    /** O servidor redesenhou a tela: ela vale de novo, com o token novo. */
    public void redrawn() {
        over = false;
    }
}
