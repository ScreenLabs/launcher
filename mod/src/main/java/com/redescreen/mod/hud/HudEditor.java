package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.hud.HudPlacement;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.StyledScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Onde o jogador arrasta as peças ligadas do HUD, com valores de exemplo. */
public final class HudEditor extends StyledScreen {

    private static final String HINT = "Arraste as peças para onde quiser";

    private static final int BUTTON_WIDTH = 110;

    private static final int BUTTON_HEIGHT = 20;

    private HudItem dragged;

    /** Em que ponto da peça o mouse a pegou. */
    private int grabX;

    private int grabY;

    public HudEditor(Screen parent) {
        super(Component.literal("Arrumar o HUD"), parent, Feature.HUD);
    }

    @Override
    protected void build() {
        dragged = null;
        int top = height / 2;

        addRenderableWidget(new MenuButton(this, new Rect(width / 2 - BUTTON_WIDTH - 3, top, BUTTON_WIDTH, BUTTON_HEIGHT),
                Component.literal("Voltar ao padrão"), Chrome.Look.QUIET, HudEditor::reset));
        addRenderableWidget(new MenuButton(this, new Rect(width / 2 + 3, top, BUTTON_WIDTH, BUTTON_HEIGHT),
                Component.literal("Pronto"), Chrome.Look.PLAY, this::onClose));
    }

    /** Só os lugares: o que está ligado continua como o jogador escolheu. */
    private static void reset() {
        ScreenMod.change(settings -> {
            Settings changed = settings;
            for (HudItem item : HudItem.values())
                changed = changed.withItem(item, Settings.defaultSpot(item).withOn(settings.items().get(item).on()));

            return changed;
        });
    }

    @Override
    protected void backdrop(Frame graphics) {
        graphics.raw().fill(0, 0, width, height, minecraft.level == null ? Paint.BG : 0x66000000);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        HudItem marked = dragged != null ? dragged : at(mouseX, mouseY);

        for (HudItem item : HudItem.values()) {
            if (!spot(item).on()) continue;

            HudPieces.Piece piece = HudPieces.sample(item, minecraft);
            Rect place = place(item, piece);

            if (item == marked) outline(graphics, place);
            piece.paint(graphics, place.x(), place.y());
        }

        text(graphics, Fonts.Face.BOLD, HINT, (width - width(Fonts.Face.BOLD, HINT)) / 2, height / 2 - 18, Paint.INK);
    }

    private static void outline(Frame graphics, Rect place) {
        graphics.raw().fill(place.x() - 1, place.y() - 1, place.right() + 1, place.bottom() + 1, Paint.PRIMARY);
        graphics.raw().fill(place.x(), place.y(), place.right(), place.bottom(), Paint.SURFACE);
    }

    private static Settings.Spot spot(HudItem item) {
        return ScreenMod.settings().items().get(item);
    }

    private Rect place(HudItem item, HudPieces.Piece piece) {
        return HudPlacement.place(spot(item), piece.width(), piece.height(), width, height);
    }

    /** A peça sob o ponto; com duas empilhadas, a que foi pintada por último. */
    private HudItem at(double x, double y) {
        HudItem found = null;
        for (HudItem item : HudItem.values()) {
            if (spot(item).on() && place(item, HudPieces.sample(item, minecraft)).contains(x, y)) found = item;
        }

        return found;
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        if (super.mouseClicked(event, doubled)) return true;

        guarded("pegar uma peça", () -> {
            dragged = event.button() == 0 ? at(event.x(), event.y()) : null;
            if (dragged == null) return;

            Rect place = place(dragged, HudPieces.sample(dragged, minecraft));
            grabX = (int) event.x() - place.x();
            grabY = (int) event.y() - place.y();
        });

        return dragged != null;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (dragged == null) return super.mouseDragged(event, dx, dy);

        guarded("mover uma peça", () -> {
            HudPieces.Piece piece = HudPieces.sample(dragged, minecraft);
            Settings.Spot moved = HudPlacement.spot(true, (int) event.x() - grabX, (int) event.y() - grabY,
                    piece.width(), piece.height(), width, height);

            ScreenMod.change(settings -> settings.withItem(dragged, moved));
        });

        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        dragged = null;

        return super.mouseReleased(event);
    }

    @Override
    public void removed() {
        ScreenMod.saveSettings();
        super.removed();
    }
}
