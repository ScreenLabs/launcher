package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.hud.HudPlacement;
import com.redescreen.mod.menu.Art;
import net.minecraft.client.Minecraft;

/** A miniatura do HUD no painel: as peças de verdade, cada uma no seu canto. */
public final class HudPreview {

    private HudPreview() {
    }

    /** {@code marked} é a peça do botão sob o mouse, ou {@code null}. Ela aparece mesmo desligada. */
    public static void paint(Frame graphics, Minecraft client, Rect where, int scale, HudItem marked) {
        float factor = HudPlacement.previewPixel(where.w(), where.h(), scale) / (float) scale;
        int width = (int) (where.w() / factor);
        int height = (int) (where.h() / factor);

        Art.scaled(graphics, where.x(), where.y(), factor, () -> {
            for (HudItem item : HudItem.values()) {
                Settings.Spot spot = ScreenMod.settings().items().get(item);
                if (!spot.on() && item != marked) continue;

                HudPieces.Piece piece = HudPieces.sample(item, client);
                Rect place = HudPlacement.place(spot, piece.width(), piece.height(), width, height);
                piece.paint(graphics, place.x(), place.y());
                if (item == marked) outline(graphics, place, Paint.PRIMARY, 1);
            }
        });
    }

    /** Só a borda, sem os cantos, a {@code out} pixels da peça. */
    static void outline(Frame graphics, Rect place, int color, int out) {
        Rect box = place.inset(-out - 1);
        graphics.raw().fill(box.x() + 1, box.y(), box.right() - 1, box.y() + 1, color);
        graphics.raw().fill(box.x() + 1, box.bottom() - 1, box.right() - 1, box.bottom(), color);
        graphics.raw().fill(box.x(), box.y() + 1, box.x() + 1, box.bottom() - 1, color);
        graphics.raw().fill(box.right() - 1, box.y() + 1, box.right(), box.bottom() - 1, color);
    }
}
