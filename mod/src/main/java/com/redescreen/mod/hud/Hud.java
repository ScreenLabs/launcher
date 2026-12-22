package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.hud.HudPlacement;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

/** O HUD do Péricles sobre o jogo, embaixo do chat. Some com F1, com o F3 aberto e enquanto está sendo arrumado. */
public final class Hud {

    private Hud() {
    }

    public static void install() {
        ClientApi.registerHud(Identifier.fromNamespaceAndPath(ScreenMod.ID, "hud"),
                graphics -> ScreenMod.guarded(Feature.HUD, "desenhar", () -> paint(graphics)));
    }

    private static void paint(Frame graphics) {
        Settings settings = ScreenMod.settings();
        Minecraft client = Minecraft.getInstance();
        if (!settings.hud() || client.player == null || ClientApi.hudHidden(client) || ClientApi.current(client) instanceof HudEditor) return;

        int width = graphics.raw().guiWidth();
        int height = graphics.raw().guiHeight();

        for (HudItem item : HudItem.values()) {
            Settings.Spot spot = settings.items().get(item);
            if (!spot.on()) continue;

            HudPieces.Piece piece = HudPieces.live(item, client);
            if (piece == null) continue;

            Rect place = HudPlacement.place(spot, piece.width(), piece.height(), width, height);
            piece.paint(graphics, place.x(), place.y());
        }
    }
}
