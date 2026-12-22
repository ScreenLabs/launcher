package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.SlimeMood;
import com.redescreen.mod.core.Wheel;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.shortcuts.WheelPainter;
import java.util.ArrayList;
import java.util.List;
import java.util.function.BiConsumer;
import java.util.function.IntConsumer;
import java.util.function.IntSupplier;
import java.util.function.Supplier;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.world.item.ItemStack;

/** A roda na tela que a edita: um clique ou as setas escolhem uma fatia, e arrastar uma até outra, ou Shift com as setas, troca as duas de lugar. */
final class WheelChooser extends ClientApi.GameButton {

    private final ButtonHost host;

    private final Supplier<List<WheelPainter.Slice>> slices;

    private final IntSupplier chosen;

    private final IntConsumer choose;

    private final BiConsumer<Integer, Integer> swap;

    /** A fatia que está sendo arrastada, ou {@code -1}, e onde o mouse está. */
    private int dragged = -1;

    private double dragX;

    private double dragY;

    WheelChooser(ButtonHost host, Rect rect, Supplier<List<WheelPainter.Slice>> slices, IntSupplier chosen, IntConsumer choose,
                 BiConsumer<Integer, Integer> swap) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), Component.empty());
        this.host = host;
        this.slices = slices;
        this.chosen = chosen;
        this.choose = choose;
        this.swap = swap;
        WheelPainter.prepare(slices.get().size());
    }

    private void tell() {
        setMessage(Component.literal("Atalho " + (chosen.getAsInt() + 1) + " de " + slices.get().size() + ": " + slices.get().get(chosen.getAsInt()).label()));
    }

    /** A fatia no ponto da tela, ou {@code -1}. */
    private int at(double x, double y) {
        return Wheel.slice(x - getX() - width / 2.0, y - getY() - height / 2.0, slices.get().size(), 3);
    }

    @Override
    public boolean isMouseOver(double x, double y) {
        return super.isMouseOver(x, y) && at(x, y) >= 0;
    }

    @Override
    public void onPress(InputWithModifiers input) {
    }

    @Override
    public void onClick(MouseButtonEvent event, boolean doubled) {
        int slice = at(event.x(), event.y());
        if (slice < 0) return;

        choose.accept(slice);
        dragged = slice;
        dragX = event.x();
        dragY = event.y();
    }

    @Override
    protected void onDrag(MouseButtonEvent event, double dx, double dy) {
        dragX = event.x();
        dragY = event.y();
    }

    @Override
    public void onRelease(MouseButtonEvent event) {
        int from = dragged;
        int to = at(event.x(), event.y());
        dragged = -1;
        if (from >= 0 && to >= 0 && from != to) swap.accept(from, to);
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!event.isLeft() && !event.isRight()) return super.keyPressed(event);

        int now = chosen.getAsInt();
        int next = Math.floorMod(now + (event.isLeft() ? -1 : 1), slices.get().size());
        if (next == now) return true;

        if (event.hasShiftDown()) swap.accept(now, next);
        else choose.accept(next);
        return true;
    }

    @Override
    protected void paintButton(Frame graphics) {
        List<WheelPainter.Slice> all = new ArrayList<>(slices.get());
        int target = dragged < 0 ? -1 : at(dragX, dragY);
        boolean moving = dragged >= 0 && target != dragged;
        ItemStack held = moving ? all.get(dragged).item() : null;
        if (moving) {
            // Já mostra a troca: a outra no lugar desta, e o lugar dela esperando.
            WheelPainter.Slice mine = all.get(dragged);
            all.set(dragged, target < 0 ? new WheelPainter.Slice(mine.label(), null, true) : all.get(target));
            if (target >= 0) all.set(target, new WheelPainter.Slice("", null, false));
        }

        Art.scaled(graphics, getX() + width / 2, getY() + height / 2, 1,
                () -> WheelPainter.paint(graphics, host, all, moving && target >= 0 ? target : chosen.getAsInt(),
                        moving ? SlimeMood.Face.UP : host.lit(this) && !all.get(chosen.getAsInt()).faint() ? SlimeMood.Face.HAPPY : SlimeMood.Face.OPEN));
        if (held != null) Art.scaled(graphics, (int) dragX, (int) dragY - 8, WheelPainter.itemScale(host), () -> graphics.item(held, -8, -8));
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        tell();
        defaultButtonNarrationText(output);
    }
}
