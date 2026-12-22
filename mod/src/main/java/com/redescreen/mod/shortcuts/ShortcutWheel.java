package com.redescreen.mod.shortcuts;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Shortcut;
import com.redescreen.mod.core.Wheel;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.menu.Textures;
import java.util.List;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.chat.Component;

/**
 * A roda de comandos da Rede Screen. Fica aberta enquanto a tecla está
 * pressionada; soltar sobre uma opção manda o comando dela, e soltar no meio ou
 * apertar Esc não manda nada.
 */
public final class ShortcutWheel extends StyledScreen {

    private static final String NOTHING = "Nenhum atalho disponível aqui";

    private final List<Shortcut> shortcuts;

    private int picked = -1;

    private ShortcutWheel(List<Shortcut> shortcuts) {
        super(Component.literal("Atalhos da Screen"), null, Feature.SHORTCUTS);
        this.shortcuts = shortcuts;
    }

    public static void install() {
        ClientTickEvents.END_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.SHORTCUTS, "ler a tecla", () -> tick(client)));
    }

    private static void tick(Minecraft client) {
        boolean pressed = false;
        while (Keys.SHORTCUTS.consumeClick()) pressed = true;

        // Um toque tão curto que a tecla já subiu não abre: a roda nunca veria a tecla ser solta.
        if (!pressed || !Keys.SHORTCUTS.isDown() || !ScreenMod.settings().shortcuts()) return;
        if (ClientApi.current(client) != null || !ScreenMod.onScreen(client)) return;

        ClientApi.open(client, new ShortcutWheel(ScreenMod.config().shortcuts().stream()
                .filter(shortcut -> ClientApi.knowsCommand(client, shortcut.command().split(" ", 2)[0]))
                .toList()));
    }

    @Override
    protected void build() {
        for (int i = 0; i < shortcuts.size(); i++) {
            // Envia os dois estados antes das letras para evitar cores trocadas no Vulkan.
            plate(slot(i), false);
            plate(slot(i), true);
        }
    }

    @Override
    protected void backdrop(Frame graphics) {
        graphics.raw().fill(0, 0, width, height, 0x66000000);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        picked = Wheel.pick(mouseX - width / 2.0, mouseY - height / 2.0, shortcuts.size());

        for (int i = 0; i < shortcuts.size(); i++) {
            Rect slot = slot(i);

            graphics.blit(plate(slot, i == picked), slot.x(), slot.y(), slot.w(), slot.h(), 0xFFFFFFFF);
            centred(graphics, Fonts.Face.BOLD, shortcuts.get(i).label(), slot, i == picked ? Paint.ON_INK : Paint.INK);
        }

        String middle = shortcuts.isEmpty() ? NOTHING : picked < 0 ? "Atalhos" : "/" + shortcuts.get(picked).command();
        // Embaixo da mira do jogo, que continua aparecendo atrás da roda.
        centred(graphics, Fonts.Face.SMALL, middle, new Rect(width / 2 - 80, height / 2 + 8, 160, 16), Paint.INK);
    }

    private Rect slot(int index) {
        return Wheel.slot(index, shortcuts.size(), width / 2, height / 2);
    }

    private Textures.Entry plate(Rect slot, boolean lit) {
        return textures().get("slot/" + scale() + (lit ? "/lit" : ""),
                () -> Chrome.button(slot.w(), slot.h(), scale(), lit ? Chrome.Look.PLAY : Chrome.Look.QUIET, false));
    }

    private void centred(Frame graphics, Fonts.Face face, String label, Rect where, int color) {
        String fitting = fit(face, label, where.w() - 8);

        text(graphics, face, fitting, where.x() + (where.w() - width(face, fitting)) / 2, Fonts.centred(face, where.y(), where.h()), color);
    }

    @Override
    public boolean keyReleased(KeyEvent event) {
        if (!Keys.SHORTCUTS.matches(event)) return super.keyReleased(event);

        finish();
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (!Keys.SHORTCUTS.matchesMouse(event)) return super.mouseReleased(event);

        finish();
        return true;
    }

    private void finish() {
        Shortcut chosen = picked < 0 ? null : shortcuts.get(picked);
        onClose();
        if (chosen == null) return;

        guarded("mandar o comando", () -> {
            ClientPacketListener connection = minecraft.getConnection();
            if (connection != null && ScreenMod.onScreen(minecraft)) connection.sendCommand(chosen.command());
        });
    }
}
