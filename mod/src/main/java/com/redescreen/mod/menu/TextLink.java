package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** Um texto clicável, sublinhado quando o mouse ou o foco está nele. É o aviso de copyright do rodapé. */
final class TextLink extends com.redescreen.mod.ClientApi.GameButton {

    private final ScreenMenu menu;

    private final Runnable action;

    TextLink(ScreenMenu menu, Rect rect, Component text, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), text);
        this.menu = menu;
        this.action = action;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    @Override
    protected void paintButton(Frame graphics) {
        Fonts.draw(graphics, menu.textures(), menu.font(), Fonts.Face.SMALL, menu.scale(), getMessage().getString(),
                getX(), getY(), Paint.MUTED);
        if (menu.lit(this)) graphics.raw().fill(getX(), getY() + 8, getX() + width, getY() + 9, Paint.MUTED);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
