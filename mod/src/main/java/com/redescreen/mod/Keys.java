package com.redescreen.mod;

import com.mojang.blaze3d.platform.InputConstants;
import net.minecraft.client.KeyMapping;
import net.minecraft.resources.Identifier;

/** As teclas do Péricles. Aparecem em Opções, Controles, e o jogador troca como qualquer outra. */
public final class Keys {

    private static final KeyMapping.Category CATEGORY =
            KeyMapping.Category.register(Identifier.fromNamespaceAndPath(ScreenMod.ID, "pericles"));

    public static final KeyMapping PANEL = new KeyMapping("key.screen.panel", InputConstants.KEY_RSHIFT, CATEGORY);

    public static final KeyMapping ZOOM = new KeyMapping("key.screen.zoom", InputConstants.KEY_C, CATEGORY);

    /** O mesmo botão do "escolher bloco" do jogo: um toque continua escolhendo, segurar abre a roda. */
    public static final KeyMapping SHORTCUTS = new KeyMapping("key.screen.shortcuts",
            InputConstants.Type.MOUSE, InputConstants.MOUSE_BUTTON_MIDDLE, CATEGORY);

    private Keys() {
    }

    static void install() {
        ClientApi.registerKey(PANEL);
        ClientApi.registerKey(ZOOM);
        ClientApi.registerKey(SHORTCUTS);
    }
}
