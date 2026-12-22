package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** A tecla de um recurso, desenhada na dica dele. Clicar nela troca a tecla. */
final class KeyCap extends ClientApi.GameButton {

    private static final int PADDING = 4;

    private final ButtonHost host;

    private final String shown;

    private final Runnable change;

    private final boolean waiting;

    private KeyCap(ButtonHost host, Rect rect, String shown, Component label, boolean waiting, Runnable change) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), label);
        this.host = host;
        this.shown = shown;
        this.change = change;
        this.waiting = waiting;
    }

    /** {@code waiting} é quando a próxima tecla apertada vai ser a dela. */
    static KeyCap at(ButtonHost host, int x, int y, int room, KeyMapping key, String name, boolean waiting, Runnable change) {
        String shown = waiting ? "Aperte uma tecla" : key.isUnbound() ? "Escolher tecla" : key.getTranslatedKeyMessage().getString();
        int wide = Fonts.width(host.font(), Fonts.Face.SMALL, host.scale(), shown) + PADDING * 2;

        return new KeyCap(host, new Rect(x, y, Math.clamp(wide, 14, Math.max(14, room)), 14), shown, Component.literal(waiting ? shown + " para " + name : "Tecla de " + name + ": " + shown), waiting, change);
    }

    @Override
    public void onPress(InputWithModifiers input) {
        change.run();
    }

    @Override
    protected void paintButton(Frame graphics) {
        boolean lit = active && host.lit(this);
        String label = Ellipsis.fit(shown, text -> Fonts.width(host.font(), Fonts.Face.SMALL, host.scale(), text), width - 4);
        int x = getX() + Math.max(2, (width - Fonts.width(host.font(), Fonts.Face.SMALL, host.scale(), label)) / 2);

        graphics.blit(host.textures().get("key/" + width + (waiting ? "/waiting" : "") + (lit ? "/lit" : ""), () -> Chrome.button(width, height, waiting ? Chrome.Look.PLAY : Chrome.Look.QUIET, lit)),
                getX(), getY(), width, height, 0xFFFFFFFF);
        Fonts.draw(graphics, host.textures(), host.font(), Fonts.Face.SMALL, host.scale(), label, x,
                Fonts.centred(Fonts.Face.SMALL, getY(), height - 1), waiting ? Paint.ON_PRIMARY : Paint.INK);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
