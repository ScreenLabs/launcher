package com.redescreen.mod.net;

import net.minecraft.client.Minecraft;

/**
 * A troca de protocolo ao entrar num servidor ou mudar de um para outro. Entre
 * avisar que troca e trocar, o cliente não tem como mandar nada; um keep-alive
 * que chega nesse instante é respondido na hora, pela thread da rede, e derruba
 * a conexão. Enquanto isso a resposta espera a thread do jogo.
 */
public final class JoinGap {

    private static volatile boolean open;

    private JoinGap() {
    }

    /** O jogo chama a troca primeiro na thread da rede, só para repassar à do jogo; essa vez não conta. */
    public static void during(Runnable change) {
        if (!Minecraft.getInstance().isSameThread()) {
            change.run();
            return;
        }

        open = true;
        try {
            change.run();
        } finally {
            open = false;
        }
    }

    public static boolean isOpen() {
        return open;
    }
}
