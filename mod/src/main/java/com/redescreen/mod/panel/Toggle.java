package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** Liga e desliga uma escolha do painel. {@code shown} vai dentro do chip; sem ele é um interruptor. */
final class Toggle extends ClientApi.GameButton {

    private static final int FADED = 0x59000000;

    private final ButtonHost host;

    private final String name;

    private final String shown;

    private final BooleanSupplier on;

    private final Consumer<Boolean> change;

    private Toggle(ButtonHost host, Rect rect, String name, String shown, BooleanSupplier on, Consumer<Boolean> change) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), narration(name, on.getAsBoolean()));
        this.host = host;
        this.name = name;
        this.shown = shown;
        this.on = on;
        this.change = change;
        // Envia os estados antes das letras para evitar cores trocadas no Vulkan.
        for (boolean lit : new boolean[] { false, true }) {
            texture(false, lit);
            texture(true, lit);
        }
    }

    static Toggle knob(ButtonHost host, Rect rect, String name, BooleanSupplier on, Consumer<Boolean> change) {
        return new Toggle(host, rect, name, null, on, change);
    }

    static Toggle chip(ButtonHost host, Rect rect, String name, String shown, BooleanSupplier on, Consumer<Boolean> change) {
        return new Toggle(host, rect, name, shown, on, change);
    }

    private static Component narration(String name, boolean on) {
        return Component.literal(name + (on ? ": ligado" : ": desligado"));
    }

    @Override
    public void onPress(InputWithModifiers input) {
        change.accept(!on.getAsBoolean());
        setMessage(narration(name, on.getAsBoolean()));
    }

    private Textures.Entry texture(boolean on, boolean lit) {
        int scale = host.scale();
        String key = (shown == null ? "switch/" : "chip/") + width + "x" + height + "@" + scale + (on ? "/on" : "") + (lit ? "/lit" : "");

        return host.textures().get(key, () -> shown == null
                ? Chrome.toggle(width, height, scale, on, lit)
                : Chrome.chip(width, height, scale, on, lit));
    }

    @Override
    protected void paintButton(Frame graphics) {
        boolean lit = active && host.lit(this);
        int fade = active ? 0xFF000000 : FADED;

        graphics.blit(texture(on.getAsBoolean(), lit), getX(), getY(), width, height, fade | 0xFFFFFF);
        if (shown == null) return;

        Fonts.Face face = Fonts.Face.SMALL;
        int wide = Fonts.width(host.font(), face, host.scale(), shown);
        int ink = on.getAsBoolean() ? Paint.ON_INK : Paint.INK;

        Fonts.draw(graphics, host.textures(), host.font(), face, host.scale(), shown, getX() + (width - wide) / 2,
                Fonts.centred(face, getY(), height), fade | ink & 0xFFFFFF);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
