package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.PauseSpot;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.Textures;
import java.util.List;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** O botão que abre o painel pelo menu do Esc. Fechar o painel volta para lá. */
public final class PauseButton implements ButtonHost {

    /** Só há um menu do Esc por vez; montar de novo troca as imagens em vez de somar. */
    private static final Textures TEXTURES = new Textures();

    private final int scale;

    private PauseButton(int scale) {
        this.scale = scale;
    }

    public static void install() {
        ScreenEvents.AFTER_INIT.register((client, screen, width, height) -> {
            // Com F3+Esc o jogo pausa sem mostrar o menu.
            if (screen instanceof PauseScreen pause && pause.showsPauseMenu())
                ScreenMod.guarded(Feature.PANEL, "montar no menu do Esc", () -> add(client, screen, width, height));
        });
    }

    private static void add(Minecraft client, Screen screen, int width, int height) {
        List<AbstractWidget> widgets = ClientApi.widgets(screen);
        List<Rect> taken = widgets.stream()
                .map(widget -> new Rect(widget.getX(), widget.getY(), widget.getWidth(), widget.getHeight()))
                .toList();
        Rect spot = PauseSpot.place(taken, width, height);
        if (spot == null) return;

        TEXTURES.clear();
        ScreenEvents.remove(screen).register(removed -> TEXTURES.clear());
        widgets.add(new MenuButton(new PauseButton(Math.max(1, client.getWindow().getGuiScale())), spot, Component.literal("Péricles, o mod"),
                Chrome.Look.QUIET, Icon.SLIME, () -> open(client, screen)));
    }

    private static void open(Minecraft client, Screen from) {
        if (ScreenMod.GUARDS.active(Feature.PANEL)) ClientApi.open(client, new PericlesPanel(from));
    }

    @Override
    public int scale() {
        return scale;
    }

    @Override
    public Textures textures() {
        return TEXTURES;
    }

    @Override
    public Font font() {
        return Minecraft.getInstance().font;
    }

    @Override
    public boolean lit(AbstractWidget widget) {
        return widget.isHovered() || widget.isFocused() && Minecraft.getInstance().getLastInputType().isKeyboard();
    }

    /** Esta tela é do jogo: um erro ao desenhar o botão não pode derrubá-la. */
    @Override
    public void painting(Runnable paint) {
        ScreenMod.guarded(Feature.PANEL, "desenhar no menu do Esc", paint);
    }
}
