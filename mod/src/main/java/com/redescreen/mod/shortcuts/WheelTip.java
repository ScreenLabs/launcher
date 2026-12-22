package com.redescreen.mod.shortcuts;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

/** "Segure" a tecla "para os atalhos", por alguns segundos ao entrar na Rede Screen, até o jogador usar a roda uma vez. */
public final class WheelTip {

    private static final String HOLD = "Segure";

    private static final String FOR = "para os atalhos";

    private static final Textures TEXTURES = new Textures();

    private static final long SHOWN_MS = 12_000;

    private static final long ASK_EVERY_MS = 1000;

    /** A conexão em que a dica está contando, por quanto tempo ela já apareceu e quando foi pintada por último. */
    private static ClientPacketListener connection;

    private static long shown;

    private static long last;

    /** Algum atalho serve neste servidor, e quando isso foi perguntado. */
    private static boolean useful;

    private static long asked;

    private WheelTip() {
    }

    public static void install() {
        ClientApi.registerHud(Identifier.fromNamespaceAndPath(ScreenMod.ID, "wheel_tip"),
                graphics -> ScreenMod.guarded(Feature.SHORTCUTS, "mostrar a dica", () -> paint(graphics, Minecraft.getInstance())));
    }

    private static void paint(Frame graphics, Minecraft client) {
        if (client.getConnection() != connection) {
            connection = client.getConnection();
            shown = 0;
            useful = false;
            asked = 0;
            TEXTURES.clear();
        }
        if (shown > SHOWN_MS || ScreenMod.settings().wheelSeen() || !ScreenMod.settings().shortcuts() || Keys.SHORTCUTS.isUnbound()
                || !ScreenMod.onScreen(client) || ClientApi.current(client) != null || ClientApi.hudHidden(client)) return;
        // O servidor conta quais comandos tem um pouco depois de o jogador entrar.
        long now = Util.getMillis();
        if (now - asked > ASK_EVERY_MS) {
            asked = now;
            useful = ShortcutWheel.available(client).contains(true);
        }
        if (!useful) return;

        // Só conta o tempo em que ela está à vista: abrir o inventário não gasta a dica.
        shown += Math.min(100, now - last);
        last = now;

        int scale = Math.max(1, client.getWindow().getGuiScale());
        String key = Keys.SHORTCUTS.getTranslatedKeyMessage().getString();
        int before = width(client, scale, HOLD) + 5;
        int cap = Math.max(14, width(client, scale, key) + 8);
        int wide = before + cap + 5 + width(client, scale, FOR);
        Rect plate = new Rect((graphics.raw().guiWidth() - wide) / 2 - 9, 40, wide + 18, 21);
        int x = plate.x() + 9;
        int y = Fonts.centred(Fonts.Face.BODY, plate.y(), plate.h() - 1);

        Art.plate(graphics, TEXTURES, "tip", plate, () -> Chrome.card(plate.w(), plate.h()));
        Art.plate(graphics, TEXTURES, "cap", new Rect(x + before, plate.y() + 3, cap, 14), () -> Chrome.button(cap, 14, Chrome.Look.PLAY, false));
        write(graphics, client, scale, HOLD, x, y, Paint.INK);
        write(graphics, client, scale, key, x + before + (cap - width(client, scale, key)) / 2, y, Paint.ON_PRIMARY);
        write(graphics, client, scale, FOR, x + before + cap + 5, y, Paint.INK);
    }

    private static int width(Minecraft client, int scale, String text) {
        return Fonts.width(client.font, Fonts.Face.BODY, scale, text);
    }

    private static void write(Frame graphics, Minecraft client, int scale, String text, int x, int y, int color) {
        Fonts.draw(graphics, TEXTURES, client.font, Fonts.Face.BODY, scale, text, x, y, color);
    }
}
