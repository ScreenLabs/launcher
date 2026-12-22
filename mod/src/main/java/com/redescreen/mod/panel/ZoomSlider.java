package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Zoom;
import com.redescreen.mod.menu.ButtonHost;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** O quanto o zoom aproxima: arrastar, clicar, − e +, a roda do mouse ou as setas do teclado. */
final class ZoomSlider extends ClientApi.GameButton {

    private static final int FADED = 0x59000000;

    private final ButtonHost host;

    private boolean sliding;

    ZoomSlider(ButtonHost host, Rect rect) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), narration());
        this.host = host;
    }

    private static Component narration() {
        return Component.literal("Zoom de " + Zoom.text(ScreenMod.settings().zoomFactor()));
    }

    private void set(double factor) {
        ScreenMod.change(settings -> settings.withZoomFactor(Math.rint(factor)));
        setMessage(narration());
    }

    private void step(int by) {
        set(Math.rint(ScreenMod.settings().zoomFactor()) + by);
    }

    private void slide(double mouseX) {
        set(Settings.MIN_ZOOM + Chrome.share(width, mouseX - getX()) * (Settings.MAX_ZOOM - Settings.MIN_ZOOM));
    }

    @Override
    public void onPress(InputWithModifiers input) {
    }

    @Override
    public void onClick(MouseButtonEvent event, boolean doubled) {
        double x = event.x() - getX();
        sliding = x >= Chrome.SLIDER_END && x < width - Chrome.SLIDER_END;

        if (sliding) slide(event.x());
        else step(x < Chrome.SLIDER_END ? -1 : 1);
    }

    @Override
    protected void onDrag(MouseButtonEvent event, double dx, double dy) {
        if (sliding) slide(event.x());
    }

    @Override
    public boolean mouseScrolled(double x, double y, double across, double down) {
        if (!active || !isMouseOver(x, y) || down == 0) return false;

        step(down > 0 ? 1 : -1);
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!active || !event.isLeft() && !event.isRight()) return super.keyPressed(event);

        step(event.isLeft() ? -1 : 1);
        return true;
    }

    @Override
    protected void paintButton(Frame graphics) {
        double share = (ScreenMod.settings().zoomFactor() - Settings.MIN_ZOOM) / (Settings.MAX_ZOOM - Settings.MIN_ZOOM);
        boolean lit = active && host.lit(this);

        graphics.blit(host.textures().get("slider/" + width + "/" + Chrome.knob(width, share) + (lit ? "/lit" : ""),
                () -> Chrome.slider(width, height, share, lit)), getX(), getY(), width, height, (active ? 0xFF000000 : FADED) | 0xFFFFFF);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
