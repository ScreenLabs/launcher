package com.redescreen.mod.zoom;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Zoom;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

/** Liga o {@link Zoom} à tecla, ao campo de visão e ao mouse. Com o recurso desligado, tudo passa como veio. */
public final class ZoomControl {

    private static final Zoom ZOOM = new Zoom();

    private ZoomControl() {
    }

    public static void install() {
        ClientTickEvents.END_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.ZOOM, "ler a tecla", () -> tick(client)));
        ClientApi.registerHud(Identifier.fromNamespaceAndPath(ScreenMod.ID, "zoom"), graphics -> ScreenMod.guarded(Feature.ZOOM, "desenhar", () -> paint(graphics)));
    }

    /** Abrir uma tela com a tecla pressionada solta o zoom. */
    private static void tick(Minecraft client) {
        Settings settings = ScreenMod.settings();
        boolean held = settings.zoom() && client.player != null && ClientApi.current(client) == null && Keys.ZOOM.isDown();

        ZOOM.hold(held, settings.zoomFactor(), Util.getMillis());
    }

    /** A força, embaixo da mira, logo depois de a roda do mouse mudar ela. */
    private static void paint(Frame graphics) {
        Minecraft client = Minecraft.getInstance();
        String told = ZOOM.told(Util.getMillis());
        if (told.isEmpty() || ClientApi.hudHidden(client)) return;

        int wide = client.font.width(told) + 5;
        int x = (graphics.raw().guiWidth() - wide) / 2;
        int y = graphics.raw().guiHeight() / 2 + 18;
        // Sem os quatro cantos, como as peças do HUD.
        graphics.raw().fill(x + 1, y, x + wide - 1, y + 1, Paint.VEIL);
        graphics.raw().fill(x, y + 1, x + wide, y + 11, Paint.VEIL);
        graphics.raw().fill(x + 1, y + 11, x + wide - 1, y + 12, Paint.VEIL);
        graphics.drawString(client.font, Component.literal(told), x + 3, y + 2, Paint.INK, true);
    }

    /** O campo de visão do mundo, em graus. */
    public static float fov(float degrees) {
        return (float) (degrees / factor());
    }

    /** O quanto o mouse vira a câmera: mais perto, mais devagar. */
    public static double turn(double amount) {
        return amount / factor();
    }

    /** {@code true} se a roda ajustou o zoom e o jogo não deve usá-la. */
    public static boolean scrolled(double delta) {
        return ScreenMod.GUARDS.active(Feature.ZOOM) && ClientApi.current(Minecraft.getInstance()) == null && ZOOM.scroll(delta, Util.getMillis());
    }

    private static double factor() {
        return ScreenMod.GUARDS.active(Feature.ZOOM) ? ZOOM.factor(Util.getMillis()) : 1;
    }
}
