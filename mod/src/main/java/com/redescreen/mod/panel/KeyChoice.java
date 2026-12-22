package com.redescreen.mod.panel;

import com.mojang.blaze3d.platform.InputConstants;
import com.redescreen.mod.Keys;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** A troca de uma tecla dentro de uma tela: espera a próxima tecla ou botão do mouse e diz se ela já tem outro uso. */
final class KeyChoice {

    private final Minecraft client;

    private final Runnable rebuild;

    private KeyMapping asked;

    KeyChoice(Minecraft client, Runnable rebuild) {
        this.client = client;
        this.rebuild = rebuild;
    }

    boolean waiting(KeyMapping key) {
        return key == asked;
    }

    void ask(KeyMapping key) {
        asked = key;
        rebuild.run();
    }

    /** {@code true} se a tecla era a resposta. Esc desiste. */
    boolean pressed(KeyEvent event) {
        if (asked == null) return false;

        if (event.isEscape()) ask(null);
        else set(InputConstants.getKey(event));

        return true;
    }

    /** {@code true} se o botão era a resposta. O esquerdo desiste, e o clique segue para onde foi dado. */
    boolean clicked(MouseButtonEvent event, KeyLine... lines) {
        if (asked == null) return false;
        if (event.button() != InputConstants.MOUSE_BUTTON_LEFT) {
            set(InputConstants.Type.MOUSE.getOrCreate(event.button()));
            return true;
        }

        boolean same = false;
        for (KeyLine line : lines) if (line != null && line.asks(asked, event.x(), event.y())) same = true;
        ask(null);

        return same;
    }

    private void set(InputConstants.Key key) {
        asked.setKey(key);
        KeyMapping.resetMapping();
        client.options.save();
        ask(null);
    }

    /** Outra ação do jogo com a mesma tecla, ou {@code null}. A escolha do Péricles e o "escolher bloco", que convive com a roda, não contam. */
    String taken(KeyMapping key) {
        if (waiting(key) || key.isUnbound() || key.isDefault()) return null;

        for (KeyMapping other : client.options.keyMappings) {
            if (other == key || other.isUnbound() || !other.same(key)) continue;
            if (key == Keys.SHORTCUTS && other == client.options.keyPickItem) continue;

            return Component.translatable(other.getName()).getString();
        }

        return null;
    }
}
