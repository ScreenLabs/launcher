package com.redescreen.mod.dev;

import com.redescreen.mod.ClientApi;
import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.Window;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.proto.ProtocolException;
import com.redescreen.mod.core.proto.UiOpen;
import com.redescreen.mod.core.proto.Wire;
import com.redescreen.mod.hud.HudEditor;
import com.redescreen.mod.menu.ScreenMenu;
import com.redescreen.mod.panel.PericlesPanel;
import com.redescreen.mod.ui.ServerScreen;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.GenericMessageScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.network.chat.Component;

/**
 * Só para desenvolvimento, com {@code SCREEN_MOD_SHOT} ou {@code SCREEN_MOD_PREVIEW}: põe a janela no
 * tamanho pedido, espera o menu aparecer, dá os cliques pedidos em
 * {@code SCREEN_MOD_CLICK}, grava uma captura da tela em que parou e fecha o
 * jogo. Com {@code SCREEN_MOD_PREVIEW}, antes dos cliques abre por cima do menu a
 * tela de servidor gravada no arquivo (uma mensagem "abrir"), sem servidor nenhum:
 * o que ela mandaria de volta vai para o log. Sem {@code SCREEN_MOD_SHOT} a prévia
 * fica aberta e o jogo não fecha. A escala de GUI pedida é trocada só em memória; antes de fechar, a
 * escala original volta e as opções são salvas, porque um teste que passa pela
 * tela de Opções faz o próprio jogo salvar a escala de teste.
 */
public final class DevCapture {

    private static final int WINDOW_WAIT_TICKS = 60;

    private static final int STATUS_WAIT_TICKS = 240;

    private static final int STEADY_TICKS = 40;

    private final DevOptions options;

    private int windowStep;

    private int windowWait;

    private int menuTicks;

    private int steady;

    private int clicked;

    private boolean previewOpen;

    private ServerScreen preview;

    private UiOpen shown;

    private int acted;

    private Integer scaleBefore;

    private boolean done;

    private DevCapture(DevOptions options) {
        this.options = options;
    }

    public static void install(DevOptions options) {
        if (options.shot() == null && options.preview() == null) return;

        ClientTickEvents.END_CLIENT_TICK.register(new DevCapture(options)::tick);
    }

    private void tick(Minecraft minecraft) {
        if (done || !windowReady(minecraft)) return;

        Screen screen = ClientApi.current(minecraft);
        if (clicked > 0 || previewOpen) {
            afterClick(minecraft, screen);
            return;
        }

        boolean menu = screen instanceof ScreenMenu || screen instanceof TitleScreen;
        if (!menu || ClientApi.hasOverlay(minecraft)) {
            menuTicks = 0;
            steady = 0;
            return;
        }

        menuTicks++;
        boolean settled = !(screen instanceof ScreenMenu own) || own.settled() || menuTicks > STATUS_WAIT_TICKS;
        if (!settled || ++steady < STEADY_TICKS) return;

        steady = 0;
        if (options.preview() != null) openPreview(minecraft);
        else if (options.open() != null) openOwn(minecraft, screen);
        else if (options.clicks().isEmpty()) shoot(minecraft);
        else click(screen);
    }

    /** Uma tela do Péricles por cima do menu; daí em diante segue como a prévia. */
    private void openOwn(Minecraft minecraft, Screen menu) {
        previewOpen = true;
        ClientApi.open(minecraft, options.open().equals("hud") ? new HudEditor(menu) : new PericlesPanel(menu));
    }

    private void openPreview(Minecraft minecraft) {
        previewOpen = true;

        try {
            Path file = Path.of(options.preview());

            if (!(Wire.read(Files.readAllBytes(file)) instanceof Wire.ServerMessage.Open(var open))) {
                ScreenMod.LOGGER.error("Prévia não abriu: {} não é uma mensagem de abrir", file);
                return;
            }

            ServerScreen screen = new ServerScreen(open, DevCapture::logPreview);

            preview = screen;
            shown = open;
            ClientApi.open(minecraft, screen);
            screen.scrollBy(options.scroll());
            if (options.hover() != null) screen.pinHover(options.hover().x(), options.hover().y());
            ScreenMod.LOGGER.info("prévia: abriu {} (token {}, {}x{})", file, open.token(), open.width(), open.height());
        } catch (IOException | ProtocolException | RuntimeException error) {
            ScreenMod.LOGGER.error("Prévia não abriu: {}", error.toString());
        }
    }

    /** O que a tela mandaria ao servidor. */
    private static void logPreview(byte[] message) {
        ByteBuffer buffer = ByteBuffer.wrap(message);
        int type = buffer.get();
        long token = buffer.getLong();

        if (type != 0) {
            ScreenMod.LOGGER.info("prévia: fechou token={}", token);
            return;
        }

        int index = 0;
        for (int shift = 0; buffer.hasRemaining(); shift += 7) {
            index |= (buffer.get() & 0x7F) << shift;
        }

        ScreenMod.LOGGER.info("prévia: clique token={} área={}", token, index);
    }

    /** Depois do primeiro clique ou da prévia vale qualquer tela: o clique pode ter saído do menu. */
    private void afterClick(Minecraft minecraft, Screen screen) {
        if (screen == null || ClientApi.hasOverlay(minecraft) || ++steady < STEADY_TICKS) return;

        steady = 0;
        if (acted < options.acts().size()) act(minecraft, screen, options.acts().get(acted++));
        else if (clicked < options.clicks().size()) click(screen);
        else shoot(minecraft);
    }

    /** Um passo de {@code SCREEN_MOD_ACT} na prévia. */
    private void act(Minecraft minecraft, Screen screen, String step) {
        ScreenMod.LOGGER.info("prévia: passo {} na tela {}", step, screen.getClass().getSimpleName());

        switch (step) {
            case "esc" -> screen.keyPressed(ClientApi.escape());
            case "cover" -> ClientApi.open(minecraft, new GenericMessageScreen(Component.literal("Outra tela por cima")));
            case "back" -> {
                if (preview != null) ClientApi.open(minecraft, preview);
            }
            case "replace" -> {
                if (preview == null || shown == null) return;

                shown = new UiOpen(shown.token() + 1, shown.escape(), shown.title(), shown.width(), shown.height(), shown.fonts(), shown.ops(), shown.boxes(), shown.hotspots());
                preview.replace(shown);
                ScreenMod.LOGGER.info("prévia: redesenhou com token={}", shown.token());
            }
            default -> { }
        }
    }

    private void click(Screen screen) {
        if (clicked == 0 && options.returning()) ScreenMod.LAST_SESSION.joined(true);

        DevOptions.Click click = options.clicks().get(clicked++);
        MouseButtonEvent event = new MouseButtonEvent(click.x(), click.y(), new MouseButtonInfo(InputConstants.MOUSE_BUTTON_LEFT, 0));

        ScreenMod.LOGGER.info("Clique de teste em {},{} na tela {}", click.x(), click.y(), screen.getClass().getSimpleName());
        screen.mouseClicked(event, false);
        screen.mouseReleased(event);
    }

    private void shoot(Minecraft minecraft) {
        done = true;
        if (options.shot() == null) return;

        ClientApi.capture(minecraft, image -> {
            try (image) {
                Path path = Path.of(options.shot()).toAbsolutePath();
                Files.createDirectories(path.getParent());
                image.writeToFile(path);
                ScreenMod.LOGGER.info("Captura do menu gravada em {}", path);
            } catch (IOException | RuntimeException error) {
                ScreenMod.LOGGER.error("Captura do menu não foi gravada", error);
            }

            if (scaleBefore != null) {
                minecraft.options.guiScale().set(scaleBefore);
                minecraft.options.save();
            }

            minecraft.stop();
        });
    }

    /** Primeiro o tamanho da janela, depois a escala: a escala máxima depende do tamanho. */
    private boolean windowReady(Minecraft minecraft) {
        DevOptions.Window wanted = options.window();
        if (wanted == null || windowStep == 2) return true;

        Window window = minecraft.getWindow();
        if (windowStep == 0) {
            window.setWindowed(wanted.width(), wanted.height());
            windowStep = 1;
            return false;
        }

        boolean sized = window.getWidth() == wanted.width() && window.getHeight() == wanted.height();
        if (!sized && ++windowWait < WINDOW_WAIT_TICKS) return false;

        scaleBefore = minecraft.options.guiScale().get();
        minecraft.options.guiScale().set(wanted.scale());
        if (!sized || window.getGuiScale() != wanted.scale()) {
            ScreenMod.LOGGER.warn("Janela pedida {}x{}@{}, ficou {}x{}@{}", wanted.width(), wanted.height(), wanted.scale(),
                    window.getWidth(), window.getHeight(), window.getGuiScale());
        }

        windowStep = 2;
        return false;
    }
}
