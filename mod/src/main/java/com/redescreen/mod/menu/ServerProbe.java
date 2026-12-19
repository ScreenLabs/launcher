package com.redescreen.mod.menu;

import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.ModConfig;
import com.redescreen.mod.core.ServerState;
import com.redescreen.mod.core.StatusTracker;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.ServerStatusPinger;
import net.minecraft.network.chat.contents.TranslatableContents;
import net.minecraft.network.protocol.status.ServerStatus;
import net.minecraft.server.network.EventLoopGroupHolder;

/**
 * Pergunta o status ao servidor com o pinger do próprio jogo, o mesmo da lista
 * de servidores. O {@link StatusTracker} decide quando; aqui só sai o ping.
 */
final class ServerProbe {

    private static final String CANNOT_CONNECT = "multiplayer.status.cannot_connect";

    private final ModConfig config;

    private final StatusTracker tracker = new StatusTracker();

    private final ServerStatusPinger pinger = new ServerStatusPinger();

    /** O ping em andamento. Só a thread do jogo mexe. */
    private ServerData pending;

    ServerProbe(ModConfig config) {
        this.config = config;
    }

    ServerState state() {
        return tracker.state();
    }

    /** Uma vez por tick da tela, na thread do jogo. */
    void tick(long nowMs) {
        tracker.tick(nowMs);
        pinger.tick();

        if (pending != null && refused(pending)) {
            pending = null;
            tracker.failed();
        }

        if (!tracker.shouldPing(nowMs)) return;

        tracker.started(nowMs);
        pending = new ServerData(config.serverName(), config.serverAddress(), ServerData.Type.OTHER);
        start(pending, EventLoopGroupHolder.remote(Minecraft.getInstance().options.useNativeTransport()));
    }

    /** A tela fechou: derruba o ping em andamento sem contar como servidor fora do ar. */
    void stop() {
        pinger.removeAll();
        pending = null;
        tracker.cancelled();
    }

    private void start(ServerData data, EventLoopGroupHolder eventLoop) {
        Thread thread = new Thread(() -> {
            // Conexão recusada ou prazo estourado saem daqui como exceção, não pelo aviso do pinger.
            Exception error = tracker.attempt(() -> pinger.pingServer(data, () -> {
            }, () -> answered(data), eventLoop));

            if (error != null) ScreenMod.LOGGER.debug("Ping de {} falhou", data.ip, error);
        }, "Screen status");

        thread.setDaemon(true);
        thread.start();
    }

    private void answered(ServerData data) {
        ServerStatus.Players players = data.players;

        if (players == null) tracker.succeeded(0, 0, data.ping);
        else tracker.succeeded(players.online(), players.max(), data.ping);
    }

    /** O pinger avisa que não conectou trocando a descrição do servidor por esta mensagem. */
    private static boolean refused(ServerData data) {
        return data.motd != null
                && data.motd.getContents() instanceof TranslatableContents contents
                && CANNOT_CONNECT.equals(contents.getKey());
    }
}
