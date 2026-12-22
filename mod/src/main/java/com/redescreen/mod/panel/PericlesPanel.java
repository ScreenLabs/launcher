package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.PanelLayout;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.hud.HudEditor;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.menu.Textures;
import java.util.function.BiFunction;
import java.util.function.Function;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.controls.KeyBindsScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;

/** O painel do Péricles: liga, desliga e ajusta cada recurso. Abre pelo menu ou pela tecla, dentro do jogo. */
public final class PericlesPanel extends StyledScreen {

    private static final String BROKEN = "Falhou; volta ao reiniciar o jogo";

    private PanelLayout layout;

    public PericlesPanel(Screen parent) {
        super(Component.literal("Péricles"), parent, Feature.PANEL);
    }

    public static void install() {
        ClientTickEvents.END_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.PANEL, "ler a tecla", () -> tick(client)));
    }

    private static void tick(Minecraft client) {
        boolean pressed = false;
        while (Keys.PANEL.consumeClick()) pressed = true;

        if (pressed && client.player != null && ClientApi.current(client) == null) ClientApi.open(client, new PericlesPanel(null));
    }

    @Override
    protected void build() {
        layout = PanelLayout.compute(width, height);
        card();

        knob(0, Feature.HUD, "HUD na tela", Settings::hud, Settings::withHud);
        for (HudItem item : HudItem.values()) {
            enabled(Feature.HUD, Toggle.chip(this, layout.chips().get(item.ordinal()), item.label(), item.label(),
                    () -> ScreenMod.settings().items().get(item).on(),
                    on -> ScreenMod.change(settings -> settings.withItem(item, settings.items().get(item).withOn(on)))));
        }

        knob(1, Feature.ZOOM, "Zoom", Settings::zoom, Settings::withZoom);
        enabled(Feature.ZOOM, button(layout.less(), "−", Chrome.Look.QUIET, () -> stepZoom(-1)));
        enabled(Feature.ZOOM, button(layout.more(), "+", Chrome.Look.QUIET, () -> stepZoom(1)));

        knob(2, Feature.MENTION, "Aviso de chat", Settings::mention, Settings::withMention);
        enabled(Feature.MENTION, Toggle.chip(this, layout.sound(), "Som do aviso", "Som",
                () -> ScreenMod.settings().mentionSound(),
                on -> ScreenMod.change(settings -> settings.withMentionSound(on))));

        knob(3, Feature.SHORTCUTS, "Atalhos da Screen", Settings::shortcuts, Settings::withShortcuts);

        addRenderableWidget(button(layout.keys(), "Trocar teclas", Chrome.Look.QUIET,
                () -> ClientApi.open(minecraft, new KeyBindsScreen(this, minecraft.options))));
        enabled(Feature.HUD, button(layout.arrange(), "Arrumar o HUD", Chrome.Look.QUIET,
                () -> ClientApi.open(minecraft, new HudEditor(this))));
        addRenderableWidget(button(layout.done(), "Pronto", Chrome.Look.PLAY, this::onClose));
    }

    private void knob(int row, Feature feature, String name, Function<Settings, Boolean> read, BiFunction<Settings, Boolean, Settings> write) {
        enabled(feature, Toggle.knob(this, layout.toggle(row), name,
                () -> read.apply(ScreenMod.settings()),
                on -> ScreenMod.change(settings -> write.apply(settings, on))));
    }

    private MenuButton button(Rect rect, String label, Chrome.Look look, Runnable action) {
        return new MenuButton(this, rect, Component.literal(label), look, action);
    }

    private void enabled(Feature feature, AbstractWidget widget) {
        widget.active = ScreenMod.GUARDS.active(feature);
        addRenderableWidget(widget);
    }

    private static void stepZoom(int by) {
        ScreenMod.change(settings -> settings.withZoomFactor(Math.rint(settings.zoomFactor()) + by));
    }

    @Override
    protected void backdrop(Frame graphics) {
        graphics.raw().fill(0, 0, width, height, minecraft.level == null ? Paint.BG : 0x80000000);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        Rect card = layout.card();
        Rect title = layout.title();

        graphics.blit(card(), card.x(), card.y(), card.w(), card.h(), 0xFFFFFFFF);
        text(graphics, Fonts.Face.TITLE, "Péricles", title.x(), Fonts.centred(Fonts.Face.TITLE, title.y(), title.h()), Paint.INK);

        row(graphics, 0, Feature.HUD, "HUD na tela", "Escolha as peças e arrume onde quiser", layout.toggle(0).x());
        row(graphics, 1, Feature.ZOOM, "Zoom", hint(Keys.ZOOM, "Segure %s e use a roda"), layout.less().x());
        row(graphics, 2, Feature.MENTION, "Aviso de chat", "Quando citarem o seu nick", layout.sound().x());
        row(graphics, 3, Feature.SHORTCUTS, "Atalhos da Screen", hint(Keys.SHORTCUTS, "Segure %s na Rede Screen"), layout.toggle(3).x());

        Rect factor = layout.factor();
        String times = factorText(ScreenMod.settings().zoomFactor());
        text(graphics, Fonts.Face.BODY, times, factor.x() + (factor.w() - width(Fonts.Face.BODY, times)) / 2,
                Fonts.centred(Fonts.Face.BODY, factor.y(), factor.h()), Paint.INK);
    }

    private Textures.Entry card() {
        Rect card = layout.card();

        return textures().get("card", () -> Chrome.card(card.w(), card.h(), scale()));
    }

    /** O nome e a dica da linha, até onde começam os controles dela. */
    private void row(Frame graphics, int index, Feature feature, String name, String hint, int controls) {
        Rect row = layout.rows().get(index);
        int room = controls - row.x() - 8;
        String shown = ScreenMod.GUARDS.active(feature) ? hint : BROKEN;

        text(graphics, Fonts.Face.BOLD, fit(Fonts.Face.BOLD, name, room), row.x(), Fonts.below(Fonts.Face.BOLD, row.y() + 5), Paint.INK);
        text(graphics, Fonts.Face.SMALL, fit(Fonts.Face.SMALL, shown, room), row.x(), Fonts.below(Fonts.Face.SMALL, row.y() + 16), Paint.MUTED);
    }

    private static String hint(KeyMapping key, String text) {
        if (key.isUnbound()) return "Sem tecla: escolha em Trocar teclas";

        return text.formatted(key.getTranslatedKeyMessage().getString());
    }

    /** {@code 4x}, ou {@code 2,5x} para um número que veio do arquivo. */
    private static String factorText(double factor) {
        long tenths = Math.round(factor * 10);

        return tenths / 10 + (tenths % 10 == 0 ? "" : "," + tenths % 10) + "x";
    }

    /** A tecla que abre também fecha. */
    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!Keys.PANEL.matches(event)) return super.keyPressed(event);

        onClose();
        return true;
    }

    @Override
    public void removed() {
        ScreenMod.saveSettings();
        super.removed();
    }
}
