package com.redescreen.mod;

import com.redescreen.mod.chat.ChatMentions;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Guards;
import com.redescreen.mod.core.LastSession;
import com.redescreen.mod.core.MenuGuard;
import com.redescreen.mod.core.ModConfig;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Shortcut;
import com.redescreen.mod.dev.DevCapture;
import com.redescreen.mod.dev.DevOptions;
import com.redescreen.mod.hud.Hud;
import com.redescreen.mod.menu.ScreenMenu;
import com.redescreen.mod.net.ScreenNet;
import com.redescreen.mod.panel.PauseButton;
import com.redescreen.mod.panel.PericlesPanel;
import com.redescreen.mod.shortcuts.ShortcutWheel;
import com.redescreen.mod.shortcuts.WheelTip;
import com.redescreen.mod.zoom.ZoomControl;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.function.UnaryOperator;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ServerData;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class ScreenMod implements ClientModInitializer {

    public static final String ID = "screen";

    public static final Logger LOGGER = LoggerFactory.getLogger(ID);

    public static final MenuGuard GUARD = new MenuGuard();

    public static final LastSession LAST_SESSION = new LastSession();

    /** Uma falha num recurso do Péricles desliga só ele. O menu tem a sua própria guarda, {@link #GUARD}. */
    public static final Guards GUARDS = new Guards();

    private static final DevOptions DEV = DevOptions.from(System.getenv());

    private static final SettingsStore SETTINGS = new SettingsStore();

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

    /** O jogador está num mundo do servidor do {@code screen.json}. */
    public static boolean onScreen(Minecraft client) {
        ServerData server = client.getCurrentServer();

        return client.level != null && server != null && config.isServer(server.ip);
    }

    public static DevOptions dev() {
        return DEV;
    }

    /** O que o jogador escolheu. Só a thread do jogo lê e muda. */
    public static Settings settings() {
        return SETTINGS.get();
    }

    /** Os atalhos da roda: os que o jogador montou ou, sem eles, os do {@code screen.json}. */
    public static List<Shortcut> shortcuts() {
        return settings().wheelOr(config.shortcuts());
    }

    /** Vale na hora; vai para o disco em {@link #saveSettings}. */
    public static void change(UnaryOperator<Settings> change) {
        SETTINGS.change(change);
    }

    public static void saveSettings() {
        SETTINGS.flush();
    }

    /** Roda um pedaço de um recurso do Péricles; um erro nele desliga o recurso e o jogo segue. */
    public static void guarded(Feature feature, String where, Runnable action) {
        if (!GUARDS.active(feature)) return;

        try {
            action.run();
        } catch (Exception | LinkageError error) {
            failed(feature, where, error);
        }
    }

    public static void failed(Feature feature, String where, Throwable cause) {
        if (GUARDS.fail(feature, where, cause))
            LOGGER.error("O recurso {} do Péricles falhou em {} e foi desligado até reiniciar", feature, where, cause);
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
        SETTINGS.load();
        DevCapture.install(DEV);
        installNet();
        guarded(Feature.PANEL, "registrar as teclas", Keys::install);
        guarded(Feature.HUD, "registrar", Hud::install);
        guarded(Feature.MENTION, "registrar", ChatMentions::install);
        guarded(Feature.ZOOM, "registrar", ZoomControl::install);
        guarded(Feature.PANEL, "registrar", PericlesPanel::install);
        guarded(Feature.PANEL, "registrar no menu do Esc", PauseButton::install);
        guarded(Feature.SHORTCUTS, "registrar", ShortcutWheel::install);
        guarded(Feature.SHORTCUTS, "registrar a dica", WheelTip::install);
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

            return DEV.server() == null ? read : read.withAddress(DEV.server());
        } catch (IOException | RuntimeException error) {
            LOGGER.warn("screen.json do mod não foi lido; usando o servidor padrão", error);
            return ModConfig.DEFAULT;
        }
    }
}
