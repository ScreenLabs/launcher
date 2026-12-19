package com.redescreen.mod.menu;

import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;

/** Um botão do jogo (foco, teclado, narração, som) com o desenho do painel. */
final class MenuButton extends AbstractButton {

    private static final int SIDE_PADDING = 6;

    private final ScreenMenu menu;

    private final Chrome.Look look;

    private final Runnable action;

    MenuButton(ScreenMenu menu, Rect rect, Component label, Chrome.Look look, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), label);
        this.menu = menu;
        this.look = look;
        this.action = action;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    @Override
    protected void renderContents(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        int scale = menu.scale();
        boolean lit = active && menu.lit(this);
        Textures.Entry texture = menu.textures().get(
                "button/" + look + "/" + width + "x" + height + "@" + scale + (lit ? "/lit" : ""),
                () -> Chrome.button(width, height, scale, look, lit));
        int fade = active ? 0xFF000000 : 0x73000000;

        graphics.blit(RenderPipelines.GUI_TEXTURED, texture.id(), getX(), getY(), 0f, 0f, width, height,
                texture.width(), texture.height(), texture.width(), texture.height(), fade | 0xFFFFFF);

        Font font = menu.font();
        Fonts.Face face = look == Chrome.Look.PLAY ? Fonts.Face.BOLD : Fonts.Face.BODY;
        int ink = look == Chrome.Look.PLAY ? Paint.ON_INK : Paint.INK;
        String label = Ellipsis.fit(getMessage().getString(), text -> Fonts.width(font, face, scale, text), width - SIDE_PADDING * 2);
        int labelWidth = Fonts.width(font, face, scale, label);

        graphics.drawString(font, Fonts.text(face, scale, label), getX() + (width - labelWidth) / 2,
                Fonts.centred(face, getY(), height), fade | ink & 0xFFFFFF, false);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
