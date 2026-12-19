package com.redescreen.mod.core;

/**
 * Desliga o menu do Screen na primeira falha. Um menu quebrado não pode
 * trancar ninguém fora do jogo: depois de uma falha vale o menu vanilla até
 * o jogo fechar.
 */
public final class MenuGuard {

    private volatile String reason;

    public boolean active() {
        return reason == null;
    }

    /** Só a primeira falha fica guardada: é ela que explica as seguintes. */
    public synchronized void fail(String where, Throwable cause) {
        if (reason != null) return;

        String message = cause.getMessage();
        reason = where + ": " + (message == null || message.isBlank() ? cause.getClass().getSimpleName() : message);
    }

    /** {@code null} enquanto o menu do Screen está valendo. */
    public String reason() {
        return reason;
    }
}
