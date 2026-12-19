package com.redescreen.mod.dev;

import com.mojang.blaze3d.platform.Window;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.menu.ScreenMenu;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;

/**
 * Só para desenvolvimento, só com {@code SCREEN_MOD_SHOT}: põe a janela no
 * tamanho pedido, espera o menu aparecer, dá os cliques pedidos em
 * {@code SCREEN_MOD_CLICK}, grava uma captura da tela em que parou e fecha o
 * jogo. A escala de GUI pedida é trocada só em memória; antes de fechar, a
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

    private Integer scaleBefore;

    private boolean done;

    private DevCapture(DevOptions options) {
        this.options = options;
    }

    public static void install(DevOptions options) {
        if (options.shot() == null) return;

        ClientTickEvents.END_CLIENT_TICK.register(new DevCapture(options)::tick);
    }

    private void tick(Minecraft minecraft) {
        if (done || !windowReady(minecraft)) return;

        Screen screen = minecraft.screen;
        if (clicked > 0) {
            afterClick(minecraft, screen);
            return;
        }

        boolean menu = screen instanceof ScreenMenu || screen instanceof TitleScreen;
        if (!menu || minecraft.getOverlay() != null) {
            menuTicks = 0;
            steady = 0;
            return;
        }

        menuTicks++;
        boolean settled = !(screen instanceof ScreenMenu own) || own.statusSettled() || menuTicks > STATUS_WAIT_TICKS;
        if (!settled || ++steady < STEADY_TICKS) return;

        steady = 0;
        if (options.clicks().isEmpty()) shoot(minecraft);
        else click(screen);
    }

    /** Depois do primeiro clique vale qualquer tela: o clique pode ter saído do menu. */
    private void afterClick(Minecraft minecraft, Screen screen) {
        if (screen == null || minecraft.getOverlay() != null || ++steady < STEADY_TICKS) return;

        steady = 0;
        if (clicked < options.clicks().size()) click(screen);
        else shoot(minecraft);
    }

    private void click(Screen screen) {
        if (clicked == 0 && options.returning()) ScreenMod.LAST_SESSION.joined(true);

        DevOptions.Click click = options.clicks().get(clicked++);
        MouseButtonEvent event = new MouseButtonEvent(click.x(), click.y(), new MouseButtonInfo(0, 0));

        ScreenMod.LOGGER.info("Clique de teste em {},{} na tela {}", click.x(), click.y(), screen.getClass().getSimpleName());
        screen.mouseClicked(event, false);
        screen.mouseReleased(event);
    }

    private void shoot(Minecraft minecraft) {
        done = true;
        Screenshot.takeScreenshot(minecraft.getMainRenderTarget(), image -> {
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
