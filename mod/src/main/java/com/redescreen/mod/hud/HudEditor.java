package com.redescreen.mod.hud;

import com.mojang.blaze3d.platform.InputConstants;
import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Scene;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.hud.HudPlacement;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.ScreenMenu;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.panel.Toggle;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Onde o jogador arruma o HUD: arrasta as peças pela tela, com valores de exemplo, e elas grudam nas margens e umas nas outras. */
public final class HudEditor extends StyledScreen {

    private static final int BAR_WIDTH = 252;

    private static final int BAR_HEIGHT = 92;

    private static final int GUIDE = 0x99FF9F1A;

    /** A moldura das peças paradas: diz que dá para pegar. */
    private static final int REST = 0x73FFB84D;

    private static final int HOVER = 0xE6FFC865;

    private static final int MAX_UNDO = 50;

    private final Deque<Map<HudItem, Settings.Spot>> undo = new ArrayDeque<>();

    /** A mesa no meio da tela, que some enquanto uma peça é arrastada. */
    private final List<AbstractWidget> controls = new ArrayList<>();

    private final List<Toggle> chips = new ArrayList<>();

    private Rect bar;

    private MenuButton back;

    private HudItem selected;

    private boolean dragging;

    /** A peça que as setas estão movendo. */
    private HudItem nudged;

    /** Em que ponto da peça o mouse a pegou. */
    private int grabX;

    private int grabY;

    private Integer guideX;

    private Integer guideY;

    public HudEditor(Screen parent) {
        super(Component.literal("Arrumar o HUD"), parent, Feature.HUD);
    }

    @Override
    protected void build() {
        controls.clear();
        dragging = false;
        // A mesa só sai do lugar quando precisa, para não fugir do mouse entre dois cliques.
        if (bar == null || bar.x() != (width - BAR_WIDTH) / 2 || bar.bottom() > height || covered(bar) > 0) bar = clearPlace();
        chips.clear();

        int inner = BAR_WIDTH - 16;
        for (HudItem item : HudItem.values()) {
            int index = item.ordinal();
            Rect place = new Rect(bar.x() + 8 + index % 3 * (inner + 3) / 3, bar.y() + 31 + index / 3 * 18, (inner - 6) / 3, 15);
            Toggle chip = Toggle.chip(this, place, item.label(), item.label(), () -> spot(item).on(), on -> turn(item, on));
            chips.add(chip);
            control(chip);
        }

        int top = bar.bottom() - 25;
        back = new MenuButton(this, new Rect(bar.x() + 8, top, 70, 18), Component.literal("Desfazer"), Chrome.Look.QUIET, null, this::undo);
        control(back);
        control(new MenuButton(this, new Rect(bar.x() + 81, top, 96, 18), Component.literal("Voltar ao padrão"), Chrome.Look.QUIET, null, this::reset));
        control(new MenuButton(this, new Rect(bar.right() - 72, top, 64, 18), Component.literal("Pronto"), Chrome.Look.PLAY, null, this::onClose));
    }

    /** O lugar mais perto do meio em que a mesa não esconde nenhuma peça, ou esconde menos. */
    private Rect clearPlace() {
        int x = (width - BAR_WIDTH) / 2;
        Rect best = null;
        int fewest = Integer.MAX_VALUE;
        int middle = (height - BAR_HEIGHT) / 2;
        for (int step = 0; step <= Math.max(0, middle - 8) / 2 * 2; step++) {
            int away = (step + 1) / 2 * 2;
            Rect candidate = new Rect(x, middle + (step % 2 == 0 ? away : -away), BAR_WIDTH, BAR_HEIGHT);
            int hidden = covered(candidate);
            if (hidden >= fewest) continue;

            best = candidate;
            fewest = hidden;
            if (hidden == 0) break;
        }

        return best;
    }

    /** Quantas peças ligadas a mesa esconde se ficar em {@code where}. */
    private int covered(Rect where) {
        int covered = 0;
        for (HudItem item : HudItem.values()) if (spot(item).on() && where.intersects(place(item))) covered++;

        return covered;
    }

    private void control(AbstractWidget widget) {
        controls.add(widget);
        addRenderableWidget(widget);
    }

    private void remember() {
        nudged = null;
        undo.push(ScreenMod.settings().items());
        while (undo.size() > MAX_UNDO) undo.removeLast();
    }

    private void undo() {
        nudged = null;
        if (undo.isEmpty()) return;

        Map<HudItem, Settings.Spot> before = undo.pop();
        ScreenMod.change(settings -> {
            Settings changed = settings;
            for (HudItem item : HudItem.values()) changed = changed.withItem(item, before.get(item));

            return changed;
        });
        rebuildWidgets();
    }

    private void turn(HudItem item, boolean on) {
        remember();
        selected = on ? item : null;
        put(item, spot(item).withOn(on));
        rebuildWidgets();
    }

    /** Só os lugares: o que está ligado continua como o jogador escolheu. */
    private void reset() {
        remember();
        for (HudItem item : HudItem.values()) put(item, item.start().withOn(spot(item).on()));
        rebuildWidgets();
    }

    private static void put(HudItem item, Settings.Spot spot) {
        ScreenMod.change(settings -> settings.withItem(item, spot));
    }

    @Override
    protected void behind(Frame graphics) {
        if (minecraft.level != null) {
            veil(graphics, 0x48);
            return;
        }

        // Fora de um mundo, o portal inteiro e escurecido por igual: no cenário do menu a esquerda é bem mais escura que a direita.
        String key = width + "x" + height + "@" + scale();
        Textures.Entry view = textures().slot("view");
        if (view == null || !view.key().equals(key)) view = textures().put("view", key, Scene.view(ScreenMenu.portal(), width * scale(), height * scale()));
        graphics.blit(view, 0, 0, width, height, 0xFFFFFFFF);
        graphics.raw().fill(0, 0, width, height, 0x5C08080C);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        for (AbstractWidget control : controls) ClientApi.show(control, !dragging);
        back.active = !undo.isEmpty();

        HudItem hovered = dragging || bar.contains(mouseX, mouseY) ? null : at(mouseX, mouseY);

        if (dragging) guides(graphics, place(selected));
        for (HudItem item : HudItem.values()) {
            if (!spot(item).on()) continue;

            HudPieces.Piece piece = HudPieces.sample(item, minecraft);
            Rect place = place(item);

            piece.paint(graphics, place.x(), place.y());
            if (item == selected) HudPreview.outline(graphics, place, Paint.PRIMARY, 1);
            else HudPreview.outline(graphics, place, item == hovered ? HOVER : REST, item == HudItem.KEYS ? 1 : -1);
        }
        if (dragging) return;

        Art.plate(graphics, textures(), "bar", bar, () -> Chrome.sheet(bar.w(), bar.h()));
        text(graphics, Fonts.Face.BOLD, "Arraste as peças pela tela", bar.x() + 8, Fonts.below(Fonts.Face.BOLD, bar.y() + 8), Paint.INK);
        text(graphics, Fonts.Face.SMALL, "Setas movem a escolhida (Shift: 10). Ctrl+Z desfaz.", bar.x() + 8, Fonts.below(Fonts.Face.SMALL, bar.y() + 19), Paint.MUTED);
    }

    /** As linhas em que a peça grudou, sem passar por cima dela. */
    private void guides(Frame graphics, Rect piece) {
        if (guideX != null) {
            graphics.raw().fill(guideX, 0, guideX + 1, piece.y() - 2, GUIDE);
            graphics.raw().fill(guideX, piece.bottom() + 2, guideX + 1, height, GUIDE);
        }
        if (guideY != null) {
            graphics.raw().fill(0, guideY, piece.x() - 2, guideY + 1, GUIDE);
            graphics.raw().fill(piece.right() + 2, guideY, width, guideY + 1, GUIDE);
        }
    }

    private static Settings.Spot spot(HudItem item) {
        return ScreenMod.settings().items().get(item);
    }

    private Rect place(HudItem item) {
        HudPieces.Piece piece = HudPieces.sample(item, minecraft);

        return HudPlacement.place(spot(item), piece.width(), piece.height(), width, height);
    }

    /** A peça sob o ponto; com duas empilhadas, a que foi pintada por último. */
    private HudItem at(double x, double y) {
        HudItem found = null;
        for (HudItem item : HudItem.values()) if (spot(item).on() && place(item).contains(x, y)) found = item;

        return found;
    }

    private void move(HudItem item, int x, int y) {
        Rect place = place(item);
        put(item, HudPlacement.spot(true, x, y, place.w(), place.h(), width, height));
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        if (!alive()) return false;
        if (super.mouseClicked(event, doubled)) return true;
        if (bar.contains(event.x(), event.y()) || event.button() != InputConstants.MOUSE_BUTTON_LEFT) return false;

        guarded("pegar uma peça", () -> {
            selected = at(event.x(), event.y());
            if (selected == null) return;

            remember();
            dragging = true;
            guideX = null;
            guideY = null;
            grabX = (int) event.x() - place(selected).x();
            grabY = (int) event.y() - place(selected).y();
        });

        return selected != null;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (!dragging) return super.mouseDragged(event, dx, dy);

        guarded("mover uma peça", () -> {
            Rect place = place(selected);
            Rect wanted = new Rect((int) event.x() - grabX, (int) event.y() - grabY, place.w(), place.h());
            List<Rect> others = new ArrayList<>();
            for (HudItem item : HudItem.values()) if (item != selected && spot(item).on()) others.add(place(item));

            HudPlacement.Snap snap = HudPlacement.snap(wanted, others, width, height);
            guideX = snap.guideX();
            guideY = snap.guideY();
            move(selected, snap.x(), snap.y());
        });

        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (!dragging) return super.mouseReleased(event);

        dragging = false;
        // Um clique sem arrastar não é uma mudança para desfazer.
        if (!undo.isEmpty() && undo.peek().equals(ScreenMod.settings().items())) undo.pop();
        nudged = null;
        rebuildWidgets();

        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!alive()) return false;
        if (event.key() == InputConstants.KEY_Z && event.hasControlDown()) {
            undo();
            return true;
        }

        if (selected == null) focused();
        int dx = event.isLeft() ? -1 : event.isRight() ? 1 : 0;
        int dy = event.isUp() ? -1 : event.isDown() ? 1 : 0;
        if (selected == null || !spot(selected).on() || dx == 0 && dy == 0) {
            boolean handled = super.keyPressed(event);
            focused();

            return handled;
        }

        guarded("mover com as setas", () -> {
            // Vários toques seguidos na mesma peça são um passo só para desfazer.
            if (nudged != selected) remember();
            nudged = selected;

            int step = event.hasShiftDown() ? 10 : 1;
            Rect place = place(selected);
            move(selected, place.x() + dx * step, place.y() + dy * step);
            if (bar.intersects(place(selected))) rebuildWidgets();
        });

        return true;
    }

    /** Andar com o teclado até uma peça ligada também a escolhe. */
    private void focused() {
        int chip = chips.indexOf(getFocused());
        if (chip >= 0 && spot(HudItem.values()[chip]).on()) selected = HudItem.values()[chip];
    }

    @Override
    public void removed() {
        ScreenMod.saveSettings();
        super.removed();
    }
}
