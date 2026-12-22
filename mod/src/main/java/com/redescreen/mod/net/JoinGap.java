package com.redescreen.mod.net;

/**
 * O fim da entrada num servidor. Entre avisar que a configuração acabou e
 * trocar para o protocolo do jogo, o cliente não tem como mandar nada; um
 * keep-alive que chega nesse instante é respondido na hora, pela thread da
 * rede, e derruba a conexão. Enquanto isso a resposta espera a thread do jogo.
 */
public final class JoinGap {

    private static volatile boolean open;

    private JoinGap() {
    }

    public static void enter() {
        open = true;
    }

    public static void leave() {
        open = false;
    }

    public static boolean isOpen() {
        return open;
    }
}
