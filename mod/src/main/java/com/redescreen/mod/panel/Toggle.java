package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** Liga e desliga uma escolha. {@code shown} vai dentro do chip; sem ele é um interruptor. */
public final class Toggle extends ClientApi.GameButton {

    private static final int FADED = 0x59000000;

    private static final int DIM = 0x80000000;

    private static final int CHECK_GAP = 5;

    private final ButtonHost host;

    private final String name;

    private final String shown;

    private final BooleanSupplier on;

    private final Consumer<Boolean> change;

    /** O resto da linha dele, que também liga e desliga: acende junto. */
    private BooleanSupplier near = () -> false;

    /** A escolha não vale agora porque o recurso dela está desligado; continua clicável. */
    private BooleanSupplier faded = () -> false;

    /** O que a narração diz agora. */
    private boolean told;

    private Toggle(ButtonHost host, Rect rect, String name, String shown, BooleanSupplier on, Consumer<Boolean> change) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), narration(name, on.getAsBoolean()));
        this.host = host;
        this.name = name;
        this.shown = shown;
        this.on = on;
        this.change = change;
        told = on.getAsBoolean();
        if (shown != null) Art.icon(host.textures(), Icon.CHECK);
        // Envia os estados antes das letras para evitar cores trocadas no Vulkan.
        for (boolean lit : new boolean[] { false, true }) {
            texture(false, lit);
            texture(true, lit);
        }
    }

    static Toggle knob(ButtonHost host, Rect rect, String name, BooleanSupplier on, Consumer<Boolean> change) {
        return new Toggle(host, rect, name, null, on, change);
    }

    public static Toggle chip(ButtonHost host, Rect rect, String name, String shown, BooleanSupplier on, Consumer<Boolean> change) {
        return new Toggle(host, rect, name, shown, on, change);
    }

    void near(BooleanSupplier near) {
        this.near = near;
    }

    public Toggle faded(BooleanSupplier faded) {
        this.faded = faded;

        return this;
    }

    private static Component narration(String name, boolean on) {
        return Component.literal(name + (on ? ": ligado" : ": desligado"));
    }

    @Override
    public void onPress(InputWithModifiers input) {
        flip();
    }

    void flip() {
        change.accept(!on.getAsBoolean());
    }

    private Textures.Entry texture(boolean on, boolean lit) {
        String key = (shown == null ? "switch/" : "chip/") + width + "x" + height + (on ? "/on" : "") + (lit ? "/lit" : "");

        return host.textures().get(key, () -> shown == null
                ? Chrome.toggle(width, height, on, lit)
                : Chrome.chip(width, height, on, lit));
    }

    @Override
    protected void paintButton(Frame graphics) {
        boolean lit = active && (host.lit(this) || near.getAsBoolean());
        int fade = !active ? FADED : faded.getAsBoolean() && !lit ? DIM : 0xFF000000;
        if (told != on.getAsBoolean()) {
            // Outra escolha pode ter mudado esta: a narração acompanha.
            told = !told;
            setMessage(narration(name, told));
        }

        graphics.blit(texture(on.getAsBoolean(), lit), getX(), getY(), width, height, fade | 0xFFFFFF);
        if (shown == null) return;

        Fonts.Face face = Fonts.Face.SMALL;
        int before = on.getAsBoolean() ? Icon.CHECK.width() + CHECK_GAP : 0;
        String label = Ellipsis.fit(shown, text -> Fonts.width(host.font(), face, host.scale(), text), width - before - 6);
        int x = getX() + (width - before - Fonts.width(host.font(), face, host.scale(), label)) / 2;
        int ink = on.getAsBoolean() ? Paint.INK : Paint.MUTED;

        if (before > 0) graphics.blit(Art.icon(host.textures(), Icon.CHECK), x, getY() + (height - Icon.CHECK.height()) / 2,
                Icon.CHECK.width(), Icon.CHECK.height(), fade | 0xFFFFFF);
        Fonts.draw(graphics, host.textures(), host.font(), face, host.scale(), label, x + before, Fonts.centred(face, getY(), height), fade | ink & 0xFFFFFF);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
