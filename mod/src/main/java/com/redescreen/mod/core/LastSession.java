package com.redescreen.mod.core;

/**
 * Lembra se a última vez que o jogador entrou num servidor foi no do Screen.
 * Ao sair de lá o jogo pediria a lista de servidores; com essa lembrança o mod
 * sabe que é hora de mostrar o menu do Screen.
 */
public final class LastSession {

    private boolean onScreenServer;

    public synchronized void joined(boolean onScreenServer) {
        this.onScreenServer = onScreenServer;
    }

    /** Vale uma vez: quem pergunta gasta a resposta. */
    public synchronized boolean takeReturnToMenu() {
        boolean was = onScreenServer;
        onScreenServer = false;

        return was;
    }
}
