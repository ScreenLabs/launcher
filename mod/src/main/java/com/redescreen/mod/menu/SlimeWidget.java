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
import java.util.concurrent.ThreadLocalRandom;
import java.util.function.BooleanSupplier;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.network.chat.Component;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.util.Util;

/**
 * O Péricles numa tela. É um botão do jogo, então também atende ao teclado e à
 * narração. Ele olha para o mouse, comemora quando {@code cheering} e dorme
 * quando ninguém mexe em nada.
 */
public final class SlimeWidget extends ClientApi.GameButton {

    private static final long PHRASE_MS = 3500;

    private static final int BUBBLE_HEIGHT = 20;

    private static final int BUBBLE_PADDING = 7;

    private final ButtonHost host;

    /** De onde até onde o balão pode ir, ou {@code null} se aqui ele não fala. */
    private final Rect air;

    private final BooleanSupplier cheering;

    private final SlimeMood mood = new SlimeMood(Util.getMillis());

    private String phrase;

    private long phraseUntil;

    public SlimeWidget(ButtonHost host, Rect rect, Rect air, BooleanSupplier cheering) {
        super(rect.x(), rect.y(), rect.w(), rect.h(), Component.literal("Péricles, o slime"));
        this.host = host;
        this.air = air;
        this.cheering = cheering;
        // Envia os quadros antes das letras para evitar cores trocadas no Vulkan.
        for (SlimeMood.Face face : SlimeMood.Face.values()) {
            Art.slime(host.textures(), face, 0);
            Art.slime(host.textures(), face, 1);
        }
    }

    public void say(String text) {
        phrase = text;
        phraseUntil = Util.getMillis() + PHRASE_MS;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        ScreenMod.guarded(Feature.SLIME, "clicar", () -> {
            mood.poke(Util.getMillis());
            say(Phrases.next(phrase, ThreadLocalRandom.current()));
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
        Minecraft client = Minecraft.getInstance();
        long now = Util.getMillis();
        double mouseX = client.mouseHandler.getScaledXPos(client.getWindow());
        double mouseY = client.mouseHandler.getScaledYPos(client.getWindow());
        SlimeMood.Pose pose = mood.pose(now, mouseX - getX() - width * 0.6, mouseY - getY() - height * 0.35, cheering.getAsBoolean());
        int pixel = width / Art.SLIME;
        int lift = pose.lift() * pixel;

        graphics.blit(Art.slime(host.textures(), pose.face(), pose.squash()), getX(), getY() - lift, width, height, 0xFFFFFFFF);
        if (air == null) return;
        if (phrase != null && now < phraseUntil) paintPhrase(graphics, getY() + 3 * pixel - lift);
        else if (pose.asleep()) paintSnore(graphics, now, pixel);
    }

    private void paintPhrase(Frame graphics, int head) {
        String text = Ellipsis.fit(phrase, candidate -> wide(Fonts.Face.SMALL, candidate), air.w() - BUBBLE_PADDING * 2);
        int w = wide(Fonts.Face.SMALL, text) + BUBBLE_PADDING * 2;
        int middle = getX() + width * 6 / 10;
        int x = Math.max(air.x(), Math.min(middle - w / 2, air.right() - w));
        int y = head - BUBBLE_HEIGHT - 2;
        int tail = middle - x - 3;

        Art.plate(graphics, host.textures(), "bubble" + tail, new Rect(x, y, w, BUBBLE_HEIGHT), () -> Chrome.bubble(w, BUBBLE_HEIGHT, tail));
        Fonts.draw(graphics, host.textures(), host.font(), Fonts.Face.SMALL, host.scale(), text, x + BUBBLE_PADDING,
                Fonts.centred(Fonts.Face.SMALL, y, BUBBLE_HEIGHT - 4), Paint.INK);
    }

    /** Dois "z" subindo e sumindo, um depois do outro. */
    private void paintSnore(Frame graphics, long now, int pixel) {
        for (int i = 0; i < 2; i++) {
            double share = Math.floorMod(now + i * 1200L, 2400) / 2400.0;
            int alpha = (int) (255 * Math.sin(Math.PI * share));
            if (alpha < 8) continue;

            Fonts.draw(graphics, host.textures(), host.font(), i == 0 ? Fonts.Face.TITLE : Fonts.Face.BOLD, host.scale(), "z",
                    getX() + width * 7 / 10 + (int) (share * 6 * pixel), getY() - (int) (share * 9 * pixel), alpha << 24 | Paint.INK & 0xFFFFFF);
        }
    }

    private int wide(Fonts.Face face, String text) {
        return Fonts.width(host.font(), face, host.scale(), text);
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
