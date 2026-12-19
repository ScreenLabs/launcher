package com.redescreen.mod.core;

/**
 * Quando perguntar o status ao servidor e o que mostrar enquanto isso. Não faz
 * rede: quem faz avisa por {@link #started}, {@link #succeeded} e {@link #failed}.
 * A resposta pode chegar de outra thread.
 */
public final class StatusTracker {

    /** Um ping que pode falhar de qualquer jeito. */
    public interface Ping {
        void run() throws Exception;
    }

    public static final long INTERVAL_MS = 30_000;

    public static final long TIMEOUT_MS = 10_000;

    private ServerState state = new ServerState.Checking();

    private boolean asked;

    private boolean pending;

    private long startedAt;

    public synchronized ServerState state() {
        return state;
    }

    public synchronized boolean shouldPing(long nowMs) {
        if (pending) return false;

        return !asked || nowMs - startedAt >= INTERVAL_MS;
    }

    /** Um ping novo não apaga a última resposta: ela fica na tela até a próxima chegar. */
    public synchronized void started(long nowMs) {
        asked = true;
        pending = true;
        startedAt = nowMs;
    }

    public synchronized void succeeded(int players, int max, long pingMs) {
        pending = false;
        state = new ServerState.Online(Math.max(players, 0), Math.max(max, 0), Math.max(pingMs, 0));
    }

    public synchronized void failed() {
        pending = false;
        state = new ServerState.Offline();
    }

    /** Ping que não respondeu no prazo conta como servidor fora do ar. */
    public synchronized void tick(long nowMs) {
        if (pending && nowMs - startedAt > TIMEOUT_MS) failed();
    }

    /**
     * Roda o ping. Qualquer exceção (host desconhecido, conexão recusada, prazo
     * estourado) conta como servidor fora do ar e é devolvida; sem exceção
     * devolve {@code null} e a resposta chega depois por {@link #succeeded}.
     * Não segura a trava enquanto o ping roda: a tela lê o status a cada quadro.
     */
    public Exception attempt(Ping ping) {
        try {
            ping.run();
            return null;
        } catch (Exception error) {
            failed();
            return error;
        }
    }

    /** O ping foi abandonado (a tela fechou). A última resposta fica, e o próximo ping sai assim que pedirem. */
    public synchronized void cancelled() {
        if (!pending) return;

        pending = false;
        asked = false;
    }
}
