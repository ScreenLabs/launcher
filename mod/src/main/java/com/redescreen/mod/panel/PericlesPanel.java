package com.redescreen.mod.panel;

import com.mojang.blaze3d.platform.InputConstants;
import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.PanelLayout;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Scene;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Surface;
import com.redescreen.mod.core.Zoom;
import com.redescreen.mod.hud.HudEditor;
import com.redescreen.mod.hud.HudPreview;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.ScreenMenu;
import com.redescreen.mod.menu.SlimeWidget;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.shortcuts.ItemIcons;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BiFunction;
import java.util.function.Function;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.controls.KeyBindsScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.world.item.ItemStack;

/** O painel do Péricles: liga, desliga e ajusta cada recurso. Abre pelo menu ou pela tecla, dentro do jogo. */
public final class PericlesPanel extends StyledScreen {

    private static final String BROKEN = "Falhou; volta ao reiniciar o jogo";

    private PanelLayout layout;

    private final List<Toggle> toggles = new ArrayList<>();

    private final List<Toggle> chips = new ArrayList<>();

    /** As dicas com tecla, a do zoom e a dos atalhos. */
    private KeyLine zoomLine;

    private KeyLine wheelLine;

    private KeyChoice choice;

    /** Os itens que desenham os atalhos da roda. */
    private List<ItemStack> icons = List.of();

    /** O cartão com o mouse no nome, ou {@code -1}. */
    private int hovered = -1;

    /** A tecla que abriu o painel já subiu. */
    private boolean released = true;

    private boolean closing;

    public PericlesPanel(Screen parent) {
        super(Component.literal("Péricles"), parent, Feature.PANEL);
    }

    public static void install() {
        ClientTickEvents.END_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.PANEL, "ler a tecla", () -> tick(client)));
    }

    private static void tick(Minecraft client) {
        boolean pressed = false;
        while (Keys.PANEL.consumeClick()) pressed = true;

        if (pressed && client.player != null && ClientApi.current(client) == null) openByKey(client);
    }

    private static void openByKey(Minecraft client) {
        PericlesPanel panel = new PericlesPanel(null);
        panel.released = !Keys.PANEL.isDown();
        ClientApi.open(client, panel);
    }

    @Override
    protected void build() {
        layout = PanelLayout.compute(width, height);
        toggles.clear();
        chips.clear();
        zoomLine = null;
        wheelLine = null;
        if (choice == null) choice = new KeyChoice(minecraft, this::rebuildWidgets);
        icons = ScreenMod.shortcuts().stream().map(shortcut -> ItemIcons.stack(shortcut.icon())).toList();
        sheet();

        knob(0, Feature.HUD, "HUD na tela", Settings::hud, Settings::withHud);
        for (HudItem item : HudItem.values()) {
            Toggle chip = Toggle.chip(this, layout.chips().get(item.ordinal()), item.label(), item.label(),
                    () -> ScreenMod.settings().items().get(item).on(), on -> choose(item, on))
                    .faded(() -> !ScreenMod.settings().hud());
            chips.add(chip);
            enabled(Feature.HUD, chip);
        }

        knob(1, Feature.ZOOM, "Zoom", Settings::zoom, Settings::withZoom);
        zoomLine = line(1, Feature.ZOOM, Keys.ZOOM, "zoom", "e use a roda");
        enabled(Feature.ZOOM, new ZoomSlider(this, layout.slider()));

        knob(2, Feature.MENTION, "Aviso de chat", Settings::mention, Settings::withMention);
        enabled(Feature.MENTION, Toggle.chip(this, layout.sound(), "Som do aviso", "Som",
                () -> ScreenMod.settings().mentionSound(),
                on -> ScreenMod.change(settings -> settings.withMentionSound(on))));

        knob(3, Feature.SHORTCUTS, "Atalhos do Screen", Settings::shortcuts, Settings::withShortcuts);
        wheelLine = line(3, Feature.SHORTCUTS, Keys.SHORTCUTS, "atalhos", "no Screen");
        enabled(Feature.SHORTCUTS, button(layout.edit(), "Editar", Chrome.Look.QUIET, null, this::edit));

        enabled(Feature.HUD, button(layout.arrange(), "Editar", Chrome.Look.QUIET, Icon.PALETTE, this::arrange));
        addRenderableWidget(button(layout.keys(), "Controles", Chrome.Look.QUIET, Icon.KEYBOARD,
                () -> ClientApi.open(minecraft, new KeyBindsScreen(this, minecraft.options))));
        addRenderableWidget(button(layout.done(), "Pronto", Chrome.Look.PLAY, null, this::onClose));

        ScreenMod.guarded(Feature.SLIME, "montar no painel", () -> addRenderableWidget(new SlimeWidget(this, layout.slime(), null, () -> false)));
    }

    /** Com o HUD desligado, mexer numa peça é querer vê-la: liga o HUD com ela ligada. */
    private static void choose(HudItem item, boolean on) {
        ScreenMod.change(settings -> settings.withItem(item, settings.items().get(item).withOn(on || !settings.hud())).withHud(true));
    }

    private void arrange() {
        ScreenMod.change(settings -> settings.withHud(true));
        ClientApi.open(minecraft, new HudEditor(this));
    }

    private void edit() {
        ScreenMod.change(settings -> settings.withShortcuts(true));
        ClientApi.open(minecraft, new ShortcutEditor(this));
    }

    private void knob(int card, Feature feature, String name, Function<Settings, Boolean> read, BiFunction<Settings, Boolean, Settings> write) {
        Toggle toggle = Toggle.knob(this, layout.toggles().get(card), name,
                () -> read.apply(ScreenMod.settings()),
                on -> ScreenMod.change(settings -> write.apply(settings, on)));
        toggle.near(() -> hovered == card);
        toggles.add(toggle);
        enabled(feature, toggle);
    }

    private MenuButton button(Rect rect, String label, Chrome.Look look, Icon icon, Runnable action) {
        return new MenuButton(this, rect, Component.literal(label), look, icon, action);
    }

    private void enabled(Feature feature, AbstractWidget widget) {
        widget.active = ScreenMod.GUARDS.active(feature);
        addRenderableWidget(widget);
    }

    /** O nome de um cartão liga e desliga como o interruptor dele. */
    private int header(double x, double y) {
        for (int i = 0; i < layout.names().size(); i++) if (layout.names().get(i).contains(x, y)) return i;

        return -1;
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        if (!alive()) return false;
        if (choice.clicked(event, zoomLine, wheelLine)) {
            closing = false;
            return true;
        }
        closing = released && Keys.PANEL.matchesMouse(event);
        if (closing) return true;
        if (super.mouseClicked(event, doubled)) return true;
        if (event.button() != InputConstants.MOUSE_BUTTON_LEFT || layout == null) return false;

        int card = header(event.x(), event.y());
        if (card >= 0 && toggles.get(card).active) {
            toggles.get(card).playDownSound(minecraft.getSoundManager());
            toggles.get(card).flip();
            return true;
        }
        if (layout.shortcuts() != null && layout.shortcuts().contains(event.x(), event.y()) && ScreenMod.GUARDS.active(Feature.SHORTCUTS)) {
            edit();
            return true;
        }
        if (layout.preview() == null || !layout.preview().contains(event.x(), event.y()) || !ScreenMod.GUARDS.active(Feature.HUD)) return false;

        if (ScreenMod.settings().hud()) arrange();
        else toggles.get(0).flip();
        return true;
    }

    @Override
    protected void behind(Frame graphics) {
        veil(graphics, minecraft.level == null ? 0xB0 : 0xA6);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        hovered = header(mouseX, mouseY);
        Art.draw(graphics, sheet(), layout.sheet().x(), layout.sheet().y());

        Rect title = layout.title();
        int top = Fonts.centred(Fonts.Face.TITLE, title.y(), title.h());
        text(graphics, Fonts.Face.TITLE, fit(Fonts.Face.TITLE, "Péricles", title.w()), title.x(), top, Paint.INK);
        int after = title.x() + width(Fonts.Face.TITLE, "Péricles") + 5;
        String tip = Keys.PANEL.isUnbound() ? "o mod" : Keys.PANEL.getTranslatedKeyMessage().getString() + " abre no jogo";
        if (after + width(Fonts.Face.SMALL, tip) > title.right()) tip = "o mod";
        if (after + width(Fonts.Face.SMALL, tip) <= title.right())
            text(graphics, Fonts.Face.SMALL, tip, after, title.y() + (title.h() + 10) / 2 - 7, Paint.MUTED);

        card(graphics, 0, Feature.HUD, Icon.HUD, "HUD na tela", null, "Escolha as peças, o lugar e as cores");
        card(graphics, 1, Feature.ZOOM, Icon.ZOOM, "Zoom", zoomLine, "");
        card(graphics, 2, Feature.MENTION, Icon.BELL, "Aviso de chat", null, "Quando citarem o seu nick");
        card(graphics, 3, Feature.SHORTCUTS, Icon.COMPASS, "Atalhos do Screen", wheelLine, "");

        Rect factor = layout.factor();
        String times = Zoom.text(ScreenMod.settings().zoomFactor());
        text(graphics, Fonts.Face.BOLD, times, factor.right() - width(Fonts.Face.BOLD, times),
                Fonts.centred(Fonts.Face.BOLD, factor.y(), factor.h()), ScreenMod.settings().zoom() ? Paint.INK : Paint.FAINT);

        if (layout.preview() != null) {
            preview(graphics);
            sample(graphics);
            shortcuts(graphics);
        }
    }

    private Textures.Entry sheet() {
        Rect sheet = layout.sheet();

        return textures().get("sheet/" + sheet.w() + "x" + sheet.h(), () -> {
            Surface surface = Chrome.sheet(sheet.w(), sheet.h());
            for (Rect card : layout.cards()) surface.draw(Chrome.card(card.w(), card.h()), card.x() - sheet.x(), card.y() - sheet.y());

            return surface;
        });
    }

    /** O ícone, o nome e a dica de um cartão. Com {@code key}, a dica é a dela. */
    private void card(Frame graphics, int index, Feature feature, Icon icon, String name, KeyLine key, String hint) {
        Rect head = layout.names().get(index);
        Rect line = layout.hints().get(index);
        int x = head.x() + icon.width() + 5;

        Art.icon(graphics, textures(), icon, head.x(), head.y() + (head.h() - icon.height()) / 2, 1);
        text(graphics, Fonts.Face.BOLD, fit(Fonts.Face.BOLD, name, head.right() - x), x, Fonts.centred(Fonts.Face.BOLD, head.y(), head.h()), Paint.INK);

        int y = Fonts.centred(Fonts.Face.SMALL, line.y(), line.h());
        if (!ScreenMod.GUARDS.active(feature)) {
            text(graphics, Fonts.Face.SMALL, fit(Fonts.Face.SMALL, BROKEN, line.w()), line.x(), y, Paint.BAD);
            return;
        }
        if (key == null) text(graphics, Fonts.Face.SMALL, fit(Fonts.Face.SMALL, hint, line.w()), line.x(), y, Paint.MUTED);
        else key.paint(graphics);
    }

    private KeyLine line(int card, Feature feature, KeyMapping key, String name, String hint) {
        if (!ScreenMod.GUARDS.active(feature)) return null;

        KeyLine line = new KeyLine(this, choice, layout.hints().get(card), key, name, hint);
        addRenderableWidget(line.cap());

        return line;
    }

    /** A miniatura da tela; o botão sob o mouse destaca a peça dele. */
    private void preview(Frame graphics) {
        Rect frame = layout.preview();
        Rect view = frame.inset(1);
        HudItem marked = null;
        for (HudItem item : HudItem.values()) if (lit(chips.get(item.ordinal()))) marked = item;

        Art.plate(graphics, textures(), "groove", frame, () -> Chrome.groove(frame.w(), frame.h()));
        graphics.blit(textures().get("view/" + view.w() + "x" + view.h() + "@" + scale(), () -> Scene.view(ScreenMenu.portal(), view.w() * scale(), view.h() * scale())),
                view.x(), view.y(), view.w(), view.h(), 0xFFFFFFFF);
        HudPreview.paint(graphics, minecraft, view, scale(), marked);
        if (ScreenMod.settings().hud()) return;

        graphics.raw().fill(view.x(), view.y(), view.right(), view.bottom(), 0xA0101014);
        String off = "Clique para ligar o HUD";
        text(graphics, Fonts.Face.BOLD, off, view.x() + (view.w() - width(Fonts.Face.BOLD, off)) / 2,
                Fonts.centred(Fonts.Face.BOLD, view.y(), view.h()), Paint.INK);
    }

    /** Uma linha de chat como ela fica quando citam o jogador, na fonte do jogo. */
    private void sample(Frame graphics) {
        Rect box = layout.sample();
        Art.plate(graphics, textures(), "groove", box, () -> Chrome.groove(box.w(), box.h()));

        boolean on = ScreenMod.settings().mention();
        String before = "Beto: oi ";
        int x = box.x() + 5;
        int y = box.y() + (box.h() - 8) / 2 + 1;
        String nick = font.plainSubstrByWidth(minecraft.getUser().getName(), box.right() - 8 - x - font.width(before));
        graphics.drawString(font, Component.literal(before), x, y, Paint.INK, true);
        graphics.drawString(font, Component.literal(nick).withStyle(style -> style.withBold(on)), x + font.width(before), y, on ? Paint.PRIMARY : Paint.INK, true);
    }

    /** Os ícones da roda, em fila; com muitos, um cobre um pouco o outro. */
    private void shortcuts(Frame graphics) {
        Rect line = layout.shortcuts();
        int step = Math.min(21, (line.w() - 16) / Math.max(1, icons.size() - 1));
        for (int i = 0; i < icons.size(); i++) if (icons.get(i) != null) graphics.item(icons.get(i), line.x() + i * step, line.y());

        if (!ScreenMod.settings().shortcuts()) graphics.raw().fill(line.x(), line.y(), line.right(), line.bottom(), 0xB01E1E25);
    }

    /** A tecla que abre também fecha, ao subir e só se foi apertada sozinha: Shift+Tab anda pelos botões. */
    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!alive()) return false;
        if (choice.pressed(event)) {
            // A tecla escolhida ainda vai subir, e isso não é um pedido para fechar.
            closing = false;
            return true;
        }

        closing = released && Keys.PANEL.matches(event);
        if (Keys.PANEL.matches(event)) return true;

        return super.keyPressed(event);
    }

    @Override
    public boolean keyReleased(KeyEvent event) {
        if (!Keys.PANEL.matches(event)) return super.keyReleased(event);

        released = true;
        if (closing) onClose();
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (!Keys.PANEL.matchesMouse(event)) return super.mouseReleased(event);

        released = true;
        if (closing) onClose();
        return true;
    }

    @Override
    public void removed() {
        ScreenMod.saveSettings();
        super.removed();
    }
}
