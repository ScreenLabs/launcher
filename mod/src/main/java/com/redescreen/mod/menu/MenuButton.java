package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import java.util.function.Supplier;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/** Um botão do jogo (foco, teclado, narração, som) com o desenho do Péricles. */
public final class MenuButton extends ClientApi.GameButton {

    private static final int EDGE = 6;

    /** A sombra embaixo do botão não conta para centralizar o texto. */
    private static final int FOOT = 2;

    private final ButtonHost host;

    private final Chrome.Look look;

    private final Runnable action;

    private final Icon icon;

    private final Supplier<String> note;

    private MenuButton(ButtonHost host, Rect rect, Component label, Chrome.Look look, Icon icon, Supplier<String> note, Runnable action) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), label);
        this.host = host;
        this.look = look;
        this.icon = icon;
        this.note = note;
        this.action = action;
        // Envia as imagens antes das letras para evitar cores trocadas no Vulkan.
        texture(false);
        texture(true);
        if (icon != null) Art.icon(host.textures(), icon);
    }

    public MenuButton(ButtonHost host, Rect rect, Component label, Chrome.Look look, Icon icon, Runnable action) {
        this(host, rect, label, look, icon, null, action);
    }

    /** O botão grande do menu, com uma segunda linha que pode mudar. */
    static MenuButton big(ButtonHost host, Rect rect, Component label, Icon icon, Supplier<String> note, Runnable action) {
        return new MenuButton(host, rect, label, Chrome.Look.PLAY, icon, note, action);
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.run();
    }

    private Textures.Entry texture(boolean lit) {
        return host.textures().get("button/" + look + "/" + width + "x" + height + (lit ? "/lit" : ""),
                () -> Chrome.button(width, height, look, lit));
    }

    @Override
    protected void paintButton(Frame graphics) {
        host.painting(() -> paint(graphics));
    }

    private void paint(Frame graphics) {
        boolean lit = active && host.lit(this);
        int fade = active ? 0xFF000000 : 0x73000000;

        graphics.blit(texture(lit), getX(), getY(), width, height, fade | 0xFFFFFF);
        if (note != null) paintBig(graphics, fade);
        else if (look == Chrome.Look.ROW) paintRow(graphics, lit, fade);
        else paintSmall(graphics, fade);
    }

    private void paintBig(Frame graphics, int fade) {
        int pixel = width >= 156 ? 2 : 1;
        int side = icon.width() * pixel;
        int body = height - FOOT;
        graphics.blit(Art.icon(host.textures(), icon), getX() + 8, getY() + (body - side) / 2, side, side, fade | 0xFFFFFF);

        int x = getX() + side + 14;
        int room = getX() + width - EDGE - x;
        int top = getY() + (body - 21) / 2;
        int ink = fade | Paint.ON_PRIMARY & 0xFFFFFF;
        write(graphics, Fonts.Face.TITLE, getMessage().getString(), x, Fonts.below(Fonts.Face.TITLE, top), room, ink);
        write(graphics, Fonts.Face.SMALL, note.get(), x, Fonts.below(Fonts.Face.SMALL, top + 15), room, ink);
    }

    private void paintRow(Frame graphics, boolean lit, int fade) {
        // Um passinho para a direita: a linha escolhida se destaca também sem a cor.
        int x = getX() + EDGE + (lit ? 2 : 0);
        graphics.blit(Art.icon(host.textures(), icon), x, getY() + (height - icon.height()) / 2, icon.width(), icon.height(), fade | 0xFFFFFF);

        x += icon.width() + 7;
        write(graphics, Fonts.Face.BOLD, getMessage().getString(), x, Fonts.centred(Fonts.Face.BOLD, getY(), height),
                getX() + width - 2 - x, fade | Paint.INK & 0xFFFFFF);
    }

    private void paintSmall(Frame graphics, int fade) {
        Fonts.Face face = look == Chrome.Look.PLAY ? Fonts.Face.BOLD : Fonts.Face.BODY;
        int before = icon == null ? 0 : icon.width() + 4;
        String label = fit(face, getMessage().getString(), Chrome.labelRoom(width) - before);
        int x = getX() + (width - before - Fonts.width(host.font(), face, host.scale(), label)) / 2;

        if (icon != null) graphics.blit(Art.icon(host.textures(), icon), x, getY() + (height - FOOT - icon.height() + 1) / 2, icon.width(), icon.height(), fade | 0xFFFFFF);
        Fonts.draw(graphics, host.textures(), host.font(), face, host.scale(), label, x + before,
                Fonts.centred(face, getY(), height - FOOT + 1), fade | (look == Chrome.Look.PLAY ? Paint.ON_PRIMARY : Paint.INK) & 0xFFFFFF);
    }

    private void write(Frame graphics, Fonts.Face face, String text, int x, int y, int room, int color) {
        Fonts.draw(graphics, host.textures(), host.font(), face, host.scale(), fit(face, text, room), x, y, color);
    }

    private String fit(Fonts.Face face, String text, int room) {
        return Ellipsis.fit(text, candidate -> Fonts.width(host.font(), face, host.scale(), candidate), Math.max(0, room));
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
