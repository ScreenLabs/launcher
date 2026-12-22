package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Feature;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Uma tela do Péricles com a cara do menu. Se ela falhar, o recurso dela é
 * desligado e o jogador volta para onde estava.
 */
public abstract class StyledScreen extends ClientApi.GameScreen implements ButtonHost {

    protected final Screen parent;

    private final Feature feature;

    private final Textures textures = new Textures();

    private int scale = 1;

    protected StyledScreen(Component title, Screen parent, Feature feature) {
        super(title);
        this.parent = parent;
        this.feature = feature;
    }

    protected abstract void build();

    /** O que a tela desenha embaixo dos botões. */
    protected abstract void paint(Frame graphics, int mouseX, int mouseY);

    @Override
    protected final void init() {
        guarded("montar", () -> {
            scale = Math.max(1, minecraft.getWindow().getGuiScale());
            build();
        });
    }

    @Override
    public final void paintScreen(Frame graphics, int mouseX, int mouseY, float partialTick) {
        guarded("desenhar", () -> {
            paint(graphics, mouseX, mouseY);
            super.paintScreen(graphics, mouseX, mouseY, partialTick);
        });
    }

    protected final void guarded(String where, Runnable action) {
        ScreenMod.guarded(feature, where, action);
    }

    @Override
    public void tick() {
        if (!ScreenMod.GUARDS.active(feature)) onClose();
    }

    @Override
    public void onClose() {
        ClientApi.open(minecraft, parent);
    }

    @Override
    public void removed() {
        textures.clear();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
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
