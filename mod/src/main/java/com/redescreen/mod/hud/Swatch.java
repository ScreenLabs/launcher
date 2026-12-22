package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rainbow;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Surface;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import java.util.function.BooleanSupplier;
import java.util.function.IntSupplier;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;

/** Uma amostra de cor que se clica: um quadradinho da paleta ou, com nome escrito, a aba de uma das cores da peça. */
final class Swatch extends ClientApi.GameButton {

    private static final int EDGE = 0xFF08080B;

    private static final int SIDE = 9;

    private final ButtonHost host;

    /** O nome escrito ao lado da cor, ou {@code null} se a amostra é o botão inteiro. */
    private final String shown;

    /** Uma cor, ou {@link Rainbow#RGB}. */
    private final IntSupplier color;

    private final BooleanSupplier picked;

    private final Runnable action;

    private Swatch(ButtonHost host, Rect rect, String name, String shown, IntSupplier color, BooleanSupplier picked, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), Component.literal(name));
        this.host = host;
        this.shown = shown;
        this.color = color;
        this.picked = picked;
        this.action = action;
        if (shown == null) return;

        // Envia os estados antes das letras para evitar cores trocadas no Vulkan.
        for (boolean lit : new boolean[] { false, true }) {
            chip(false, lit);
            chip(true, lit);
        }
    }

    static Swatch of(ButtonHost host, Rect rect, String name, int color, BooleanSupplier picked, Runnable action) {
        return new Swatch(host, rect, name, null, () -> color, picked, action);
    }

    static Swatch tab(ButtonHost host, Rect rect, String name, IntSupplier color, BooleanSupplier picked, Runnable action) {
        return new Swatch(host, rect, "Cor: " + name, name, color, picked, action);
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    private Textures.Entry chip(boolean on, boolean lit) {
        return host.textures().get("chip/" + width + "x" + height + (on ? "/on" : "") + (lit ? "/lit" : ""), () -> Chrome.chip(width, height, on, lit));
    }

    @Override
    protected void paintButton(Frame graphics) {
        boolean lit = host.lit(this);
        boolean on = picked.getAsBoolean();
        Rect all = new Rect(getX(), getY(), width, height);
        if (shown == null) {
            paint(graphics, all, now(all.x()), on ? Paint.INK : lit ? 0xFFB8B8C2 : EDGE, on);
            return;
        }

        graphics.blit(chip(on, lit), getX(), getY(), width, height, 0xFFFFFFFF);
        Fonts.Face face = Fonts.Face.SMALL;
        String label = Ellipsis.fit(shown, text -> Fonts.width(host.font(), face, host.scale(), text), width - SIDE - 11);
        int x = getX() + (width - SIDE - 5 - Fonts.width(host.font(), face, host.scale(), label)) / 2;
        paint(graphics, new Rect(x, getY() + (height - SIDE) / 2, SIDE, SIDE), now(x), EDGE, false);
        Fonts.draw(graphics, host.textures(), host.font(), face, host.scale(), label, x + SIDE + 5, Fonts.centred(face, getY(), height), on ? Paint.INK : Paint.MUTED);
    }

    private int now(int x) {
        return Rainbow.at(color.getAsInt(), Util.getMillis(), x);
    }

    /** Um bloquinho da cor, com a luz em cima e a sombra embaixo como as outras placas. */
    private static void paint(Frame graphics, Rect box, int color, int edge, boolean thick) {
        graphics.raw().fill(box.x(), box.y(), box.right(), box.bottom(), edge);
        Rect fill = box.inset(thick ? 2 : 1);
        if (thick) graphics.raw().fill(box.x() + 1, box.y() + 1, box.right() - 1, box.bottom() - 1, EDGE);
        graphics.raw().fill(fill.x(), fill.y(), fill.right(), fill.bottom(), color);
        graphics.raw().fill(fill.x(), fill.y(), fill.right(), fill.y() + 1, Surface.mix(color, 0xFFFFFFFF, 0.4));
        graphics.raw().fill(fill.x(), fill.bottom() - 1, fill.right(), fill.bottom(), Surface.mix(color, 0xFF000000, 0.3));
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
