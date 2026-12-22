package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.hud.HudPlacement;
import com.redescreen.mod.panel.PericlesPanel;
import com.redescreen.mod.panel.ShortcutEditor;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

/** O HUD do Péricles sobre o jogo, embaixo do chat. Some com F1, com o F3 aberto e atrás do painel. */
public final class Hud {

    private Hud() {
    }

    public static void install() {
        ClientApi.registerHud(Identifier.fromNamespaceAndPath(ScreenMod.ID, "hud"),
                graphics -> ScreenMod.guarded(Feature.HUD, "desenhar", () -> paint(graphics)));
        ClientApi.replaceEffects(() -> on(Minecraft.getInstance()) && ScreenMod.settings().items().get(HudItem.EFFECTS).on());
    }

    private static boolean on(Minecraft client) {
        return ScreenMod.GUARDS.active(Feature.HUD) && ScreenMod.settings().hud() && client.player != null && !ClientApi.hudHidden(client);
    }

    /** As telas do Péricles, menos a roda, já mostram o HUD ou cobrem a tela. */
    private static boolean shown(Minecraft client) {
        return on(client) && !(ClientApi.current(client) instanceof HudEditor || ClientApi.current(client) instanceof PericlesPanel
                || ClientApi.current(client) instanceof ShortcutEditor);
    }

    private static void paint(Frame graphics) {
        Minecraft client = Minecraft.getInstance();
        if (!shown(client)) return;

        int width = graphics.raw().guiWidth();
        int height = graphics.raw().guiHeight();
        List<HudPieces.Piece> pieces = new ArrayList<>();
        List<Rect> placed = new ArrayList<>();
        Set<Integer> empty = new HashSet<>();

        for (HudItem item : HudItem.values()) {
            Settings.Spot spot = ScreenMod.settings().items().get(item);
            if (!spot.on()) continue;

            HudPieces.Piece piece = HudPieces.live(item, client);
            if (piece == null) empty.add(pieces.size());
            // Uma peça sem nada para mostrar guarda o lugar do exemplo dela, para as vizinhas fecharem o buraco.
            HudPieces.Piece size = piece == null ? HudPieces.sample(item, client) : piece;
            pieces.add(piece);
            placed.add(HudPlacement.place(spot, size.width(), size.height(), width, height));
        }

        List<Rect> places = HudPlacement.collapse(placed, empty, height);
        for (int i = 0; i < places.size(); i++) if (!empty.contains(i)) pieces.get(i).paint(graphics, places.get(i).x(), places.get(i).y());
    }
}
