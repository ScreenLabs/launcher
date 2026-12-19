package com.redescreen.mod;

import com.redescreen.mod.core.LastSession;
import com.redescreen.mod.core.MenuGuard;
import com.redescreen.mod.core.ModConfig;
import com.redescreen.mod.dev.DevCapture;
import com.redescreen.mod.dev.DevOptions;
import com.redescreen.mod.menu.ScreenMenu;
import com.redescreen.mod.net.ScreenNet;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.multiplayer.ServerData;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class ScreenMod implements ClientModInitializer {

    public static final String ID = "screen";

    public static final Logger LOGGER = LoggerFactory.getLogger(ID);

    public static final MenuGuard GUARD = new MenuGuard();

    public static final LastSession LAST_SESSION = new LastSession();

    private static final DevOptions DEV = DevOptions.from(System.getenv());

    private static ModConfig config = ModConfig.DEFAULT;

    public static String version() {
        return FabricLoader.getInstance()
                .getModContainer(ID)
                .map(mod -> mod.getMetadata().getVersion().getFriendlyString())
                .orElse("?");
    }

    /** O que veio no {@code screen.json} do jar; o que faltar ou vier errado fica no padrão. */
    public static ModConfig config() {
        return config;
    }

    public static DevOptions dev() {
        return DEV;
    }

    /** Desliga o menu do Screen até o jogo reiniciar. Só a primeira falha é registrada. */
    public static void menuFailed(String where, Throwable cause) {
        if (!GUARD.active()) return;

        GUARD.fail(where, cause);
        LOGGER.error("O menu do Screen falhou em {} e foi desligado; o jogo segue com o menu padrão", where, cause);
    }

    @Override
    public void onInitializeClient() {
        config = readConfig();
        DevCapture.install(DEV);
        installNet();
        ClientPlayConnectionEvents.JOIN.register((handler, sender, client) -> client.execute(() -> {
            ServerData server = client.getCurrentServer();

            LAST_SESSION.joined(server != null && config.isServer(server.ip));
            ScreenMenu.releaseTextures();
        }));

        LOGGER.info("Screen mod {} carregado (servidor {})", version(), config.serverAddress());
    }

    /** As telas do servidor são um extra: se o registro dos canais falhar, o resto do mod segue. */
    private static void installNet() {
        try {
            ScreenNet.install();
        } catch (RuntimeException | LinkageError error) {
            LOGGER.error("Canais do Screen não foram registrados; telas do servidor seguem na dialog do jogo", error);
        }
    }

    private static ModConfig readConfig() {
        Path file = FabricLoader.getInstance()
                .getModContainer(ID)
                .flatMap(mod -> mod.findPath("screen.json"))
                .orElse(null);
        if (file == null) return ModConfig.DEFAULT;

        try {
            ModConfig read = ModConfig.parse(Files.readString(file, StandardCharsets.UTF_8));

            return DEV.server() == null ? read : new ModConfig(read.serverName(), DEV.server());
        } catch (IOException | RuntimeException error) {
            LOGGER.warn("screen.json do mod não foi lido; usando o servidor padrão", error);
            return ModConfig.DEFAULT;
        }
    }
}
