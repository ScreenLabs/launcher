package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** Um botão do jogo (foco, teclado, narração, som) com o desenho do painel. */
final class MenuButton extends com.redescreen.mod.ClientApi.GameButton {

    private static final int SIDE_PADDING = 6;

    private final ScreenMenu menu;

    private final Chrome.Look look;

    private final Runnable action;

    MenuButton(ScreenMenu menu, Rect rect, Component label, Chrome.Look look, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), label);
        this.menu = menu;
        this.look = look;
        this.action = action;
        // Envia os dois estados antes das letras para evitar cores trocadas no Vulkan.
        texture(false);
        texture(true);
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    private Textures.Entry texture(boolean lit) {
        int scale = menu.scale();
        return menu.textures().get(
                "button/" + look + "/" + width + "x" + height + "@" + scale + (lit ? "/lit" : ""),
                () -> Chrome.button(width, height, scale, look, lit));
    }

    @Override
    protected void paintButton(Frame graphics) {
        int scale = menu.scale();
        Textures.Entry texture = texture(active && menu.lit(this));
        int fade = active ? 0xFF000000 : 0x73000000;

        graphics.blit(texture, getX(), getY(), width, height, fade | 0xFFFFFF);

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
