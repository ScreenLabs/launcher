package com.redescreen.mod.menu;

import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;

/** Um texto clicável, sublinhado quando o mouse ou o foco está nele. É o aviso de copyright do rodapé. */
final class TextLink extends AbstractButton {

    private final ScreenMenu menu;

    private final Component underlined;

    private final Runnable action;

    TextLink(ScreenMenu menu, Rect rect, Component text, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), text);
        this.menu = menu;
        this.underlined = text.copy().withStyle(Style.EMPTY.withUnderlined(true));
        this.action = action;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    @Override
    protected void renderContents(GuiGraphics graphics, int mouseX, int mouseY, float partialTick) {
        graphics.drawString(menu.font(), menu.lit(this) ? underlined : getMessage(), getX(), getY(), Paint.MUTED, false);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
