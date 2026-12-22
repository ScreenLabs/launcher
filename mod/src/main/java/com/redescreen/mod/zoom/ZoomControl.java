package com.redescreen.mod.zoom;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Zoom;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.util.Util;

/** Liga o {@link Zoom} à tecla, ao campo de visão e ao mouse. Com o recurso desligado, tudo passa como veio. */
public final class ZoomControl {

    private static final Zoom ZOOM = new Zoom();

    private ZoomControl() {
    }

    public static void install() {
        ClientTickEvents.END_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.ZOOM, "ler a tecla", () -> tick(client)));
    }

    /** Abrir uma tela com a tecla pressionada solta o zoom. */
    private static void tick(Minecraft client) {
        Settings settings = ScreenMod.settings();
        boolean held = settings.zoom() && client.player != null && ClientApi.current(client) == null && Keys.ZOOM.isDown();

        ZOOM.hold(held, settings.zoomFactor(), Util.getMillis());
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
