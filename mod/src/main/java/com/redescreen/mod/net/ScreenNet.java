package com.redescreen.mod.net;

import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.proto.ProtocolException;
import com.redescreen.mod.core.proto.Wire;
import com.redescreen.mod.ui.ServerScreen;
import net.fabricmc.fabric.api.client.networking.v1.C2SPlayChannelEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.client.Minecraft;

/**
 * A conversa com o plugin {@code resourcepack}. O mod só fala quando o servidor anuncia o canal
 * {@code screen:hello}; em qualquer outro servidor nada é mandado. Depois do "oi", o servidor
 * pode mandar telas por {@code screen:ui} no lugar da dialog.
 */
public final class ScreenNet {

    private static boolean greeted;

    private ScreenNet() {}

    public static void install() {
        PayloadTypeRegistry.playC2S().register(HelloPayload.TYPE, HelloPayload.CODEC);
        PayloadTypeRegistry.playC2S().register(UiPayload.TYPE, UiPayload.CODEC);
        PayloadTypeRegistry.playS2C().register(UiPayload.TYPE, UiPayload.CODEC);

        ClientPlayNetworking.registerGlobalReceiver(UiPayload.TYPE, (payload, context) -> {
            Minecraft client = context.client();

            client.execute(() -> receive(client, payload.bytes()));
        });
        ClientPlayConnectionEvents.INIT.register((handler, client) -> greeted = false);
        ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> greeted = false);
        ClientPlayConnectionEvents.JOIN.register((handler, sender, client) -> client.execute(ScreenNet::greet));
        C2SPlayChannelEvents.REGISTER.register((handler, sender, client, channels) -> {
            if (channels.contains(HelloPayload.ID)) client.execute(ScreenNet::greet);
        });
    }

    /** Uma vez por conexão, e só se o servidor escuta o canal. */
    private static void greet() {
        if (greeted) return;

        try {
            if (!ClientPlayNetworking.canSend(HelloPayload.TYPE)) return;

            greeted = true;
            ClientPlayNetworking.send(new HelloPayload(Wire.hello(ScreenMod.version())));
            ScreenMod.LOGGER.info("Servidor fala com o mod do Screen: telas pelo protocolo {}", Wire.PROTOCOL);
        } catch (IllegalStateException error) {
            ScreenMod.LOGGER.debug("Sem conexão para se apresentar ao servidor", error);
        }
    }

    private static void receive(Minecraft client, byte[] bytes) {
        try {
            switch (Wire.read(bytes)) {
                case Wire.ServerMessage.Open(var open) -> {
                    if (client.screen instanceof ServerScreen current) current.replace(open);
                    else client.setScreen(new ServerScreen(open, ScreenNet::send));
                }
                case Wire.ServerMessage.Close(long token) -> {
                    if (client.screen instanceof ServerScreen current && (token == 0 || token == current.token())) current.closeFromServer();
                }
            }
        } catch (ProtocolException error) {
            ScreenMod.LOGGER.warn("Mensagem de tela recusada: {}", error.getMessage());
        } catch (RuntimeException | LinkageError error) {
            ScreenMod.LOGGER.error("Tela do servidor não abriu", error);
        }
    }

    private static void send(byte[] bytes) {
        try {
            if (ClientPlayNetworking.canSend(UiPayload.TYPE)) ClientPlayNetworking.send(new UiPayload(bytes));
        } catch (IllegalStateException error) {
            ScreenMod.LOGGER.debug("Sem conexão para responder ao servidor", error);
        }
    }
}
