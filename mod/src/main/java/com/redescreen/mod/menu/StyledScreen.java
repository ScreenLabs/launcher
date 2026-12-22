package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;

/**
 * Uma tela do Péricles com a cara do menu. Se ela falhar, o recurso dela é
 * desligado e o jogador volta para onde estava.
 */
public abstract class StyledScreen extends ClientApi.GameScreen implements ButtonHost {

    private static final long ENTRANCE_MS = 160;

    /** De quantos pixels abaixo a tela sobe ao entrar. */
    private static final int RISE = 10;

    protected final Screen parent;

    private final Feature feature;

    private final Textures textures = new Textures();

    private int scale = 1;

    /** Quando a tela abriu. Mudar o tamanho da janela não abre de novo. */
    private long opened;

    protected StyledScreen(Component title, Screen parent, Feature feature) {
        super(title);
        this.parent = parent;
        this.feature = feature;
    }

    protected abstract void build();

    /** O que fica atrás de tudo: {@link #veil} ou um fundo próprio. */
    protected abstract void behind(Frame graphics);

    /** O que a tela desenha embaixo dos botões. */
    protected abstract void paint(Frame graphics, int mouseX, int mouseY);

    @Override
    protected final void init() {
        guarded("montar", () -> {
            if (opened == 0) opened = Util.getMillis();
            scale = Math.max(1, minecraft.getWindow().getGuiScale());
            build();
        });
    }

    @Override
    protected final void backdrop(Frame graphics) {
        guarded("desenhar o fundo", () -> behind(graphics));
    }

    /** {@code false} depois de uma falha: a tela pode estar pela metade até fechar, no próximo tick. */
    protected final boolean alive() {
        return ScreenMod.GUARDS.active(feature);
    }

    @Override
    public final void paintScreen(Frame graphics, int mouseX, int mouseY, float partialTick) {
        guarded("desenhar", () -> Art.scaled(graphics, 0, (1 - entrance()) * RISE, 1, () -> {
            paint(graphics, mouseX, mouseY);
            super.paintScreen(graphics, mouseX, mouseY, partialTick);
        }));
    }

    /** De 0 a 1 enquanto a tela entra. */
    protected final float entrance() {
        return Art.ease(Util.getMillis() - opened, ENTRANCE_MS);
    }

    /** Escurece o que está atrás: o mundo ou, fora dele, o cenário do menu. {@code veil} é a opacidade no fim da entrada, de 0 a 255. */
    protected final void veil(Frame graphics, int veil) {
        if (minecraft.level == null && !ScreenMenu.paintScenery(graphics, width, height)) graphics.raw().fill(0, 0, width, height, Paint.BG);

        graphics.raw().fill(0, 0, width, height, (int) (veil * entrance()) << 24 | 0x08080C);
    }

    /** Montar de novo não tira o teclado de onde ele estava. */
    @Override
    protected void rebuildWidgets() {
        int focused = children().indexOf(getFocused());
        super.rebuildWidgets();
        if (focused >= 0 && focused < children().size() && minecraft.getLastInputType().isKeyboard()) setInitialFocus(children().get(focused));
    }

    /** Um clique que monta a tela de novo deixaria o foco no botão que saiu, e o Enter ainda o apertaria. */
    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        boolean taken = super.mouseClicked(event, doubled);
        if (getFocused() != null && !children().contains(getFocused())) setFocused(null);

        return taken;
    }

    protected final void guarded(String where, Runnable action) {
        ScreenMod.guarded(feature, where, action);
    }

    @Override
    public void tick() {
        if (!alive()) onClose();
    }

    @Override
    public void onClose() {
        ClientApi.open(minecraft, parent);
    }

    @Override
    public void removed() {
        textures.clear();
    }

    /** Aberta pelo menu do Esc, a tela mantém o jogo pausado como ele estava. */
    @Override
    public boolean isPauseScreen() {
        return parent != null && parent.isPauseScreen();
    }

    @Override
    public int scale() {
        return scale;
    }

    @Override
    public Textures textures() {
        return textures;
    }

    @Override
    public Font font() {
        return font;
    }

    @Override
    public boolean lit(AbstractWidget widget) {
        return widget.isHovered() || widget.isFocused() && minecraft.getLastInputType().isKeyboard();
    }

    protected final void text(Frame graphics, Fonts.Face face, String text, int x, int y, int color) {
        Fonts.draw(graphics, textures, font, face, scale, text, x, y, color);
    }

    protected final int width(Fonts.Face face, String text) {
        return Fonts.width(font, face, scale, text);
    }

    protected final String fit(Fonts.Face face, String text, int max) {
        return Ellipsis.fit(text, candidate -> width(face, candidate), Math.max(max, 0));
    }
}
