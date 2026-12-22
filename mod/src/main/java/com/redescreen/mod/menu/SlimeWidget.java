package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Phrases;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.SlimeMood;
import com.redescreen.mod.core.Surface;
import java.util.concurrent.ThreadLocalRandom;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.util.Util;

/** O Péricles no menu. É um botão do jogo, então também atende ao teclado e à narração. */
final class SlimeWidget extends ClientApi.GameButton {

    private static final Identifier ART = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/pericles.png");

    /** Lado de cada um dos dois quadros da arte: olhos abertos e fechados. */
    private static final int FRAME = 32;

    private static final long PHRASE_MS = 3000;

    private static final int BUBBLE_HEIGHT = 16;

    private static final int BUBBLE_PADDING = 6;

    private static Surface art;

    private final ButtonHost host;

    private final int room;

    private final SlimeMood mood = new SlimeMood(Util.getMillis());

    private String phrase;

    private long phraseUntil;

    /** {@code room} é a maior largura do balão, que cresce para a esquerda. */
    SlimeWidget(ButtonHost host, Rect rect, int room) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), Component.literal("Péricles, o slime"));
        this.host = host;
        this.room = room;
        // Envia os dois quadros antes das letras para evitar cores trocadas no Vulkan.
        frame(false);
        frame(true);
    }

    @Override
    public void onPress(InputWithModifiers input) {
        ScreenMod.guarded(Feature.SLIME, "clicar", () -> {
            long now = Util.getMillis();

            mood.poke(now);
            phrase = Phrases.next(phrase, ThreadLocalRandom.current());
            phraseUntil = now + PHRASE_MS;
        });
    }

    @Override
    public void playDownSound(SoundManager sounds) {
        ScreenMod.guarded(Feature.SLIME, "tocar o som", () -> sounds.play(ClientApi.sound(SoundEvents.SLIME_SQUISH_SMALL, 1f, 0.5f)));
    }

    @Override
    protected void paintButton(Frame graphics) {
        ScreenMod.guarded(Feature.SLIME, "desenhar", () -> paint(graphics));
        if (!ScreenMod.GUARDS.active(Feature.SLIME)) visible = false;
    }

    private void paint(Frame graphics) {
        long now = Util.getMillis();
        SlimeMood.Pose pose = mood.pose(now, host.lit(this));
        int tall = (int) Math.round(height * pose.squash());
        int top = getY() + height - tall - (int) Math.round(height * pose.lift());

        graphics.blit(frame(pose.blink()), getX(), top, width, tall, 0xFFFFFFFF);
        if (phrase != null && now < phraseUntil) paintPhrase(graphics);
    }

    private void paintPhrase(Frame graphics) {
        Fonts.Face face = Fonts.Face.SMALL;
        int scale = host.scale();
        String text = Ellipsis.fit(phrase, candidate -> Fonts.width(host.font(), face, scale, candidate), room - BUBBLE_PADDING * 2);
        int wide = Fonts.width(host.font(), face, scale, text) + BUBBLE_PADDING * 2;
        int x = getX() + width - wide;
        int y = getY() - height / 4 - BUBBLE_HEIGHT;
        Textures.Entry plate = host.textures().get("bubble/" + wide + "@" + scale,
                () -> Chrome.button(wide, BUBBLE_HEIGHT, scale, Chrome.Look.QUIET, false));

        graphics.blit(plate, x, y, wide, BUBBLE_HEIGHT, 0xFFFFFFFF);
        Fonts.draw(graphics, host.textures(), host.font(), face, scale, text, x + BUBBLE_PADDING, Fonts.centred(face, y, BUBBLE_HEIGHT), Paint.INK);
    }

    private Textures.Entry frame(boolean blink) {
        int side = width * host.scale();

        return host.textures().get("slime/" + side + (blink ? "/blink" : ""), () -> {
            if (art == null) art = Textures.read(ART);

            return art.part(blink ? FRAME : 0, 0, FRAME, FRAME).resized(side, side);
        });
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
