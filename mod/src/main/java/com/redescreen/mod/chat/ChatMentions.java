package com.redescreen.mod.chat;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.chat.Mention;
import com.redescreen.mod.core.chat.OwnMessages;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;
import net.minecraft.network.chat.TextColor;
import net.minecraft.network.chat.contents.TranslatableContents;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.util.Util;

/** Destaca o nick do jogador no chat e toca um som quando alguém o cita. Só muda o que aparece na tela. */
public final class ChatMentions {

    private static final long SOUND_EVERY_MS = 1000;

    private static final OwnMessages OWN = new OwnMessages();

    private static long lastSound = -SOUND_EVERY_MS;

    private ChatMentions() {
    }

    public static void install() {
        ClientSendMessageEvents.CHAT.register(message -> OWN.sent(message, Util.getMillis()));
    }

    /** A linha que vai para o chat, com o nick destacado; a mesma de antes se não há citação. */
    public static Component incoming(Component line) {
        if (!ScreenMod.GUARDS.active(Feature.MENTION) || !ScreenMod.settings().mention()) return line;

        try {
            return mark(line);
        } catch (Exception | LinkageError error) {
            ScreenMod.failed(Feature.MENTION, "ler o chat", error);
            return line;
        }
    }

    private static Component mark(Component line) {
        Minecraft client = Minecraft.getInstance();
        if (client.player == null) return line;

        TranslatableContents game = line.getContents() instanceof TranslatableContents contents ? contents : null;
        String key = game == null ? null : game.getKey();
        if (!Mention.counts(key)) return line;

        List<Style> styles = new ArrayList<>();
        List<String> parts = new ArrayList<>();
        ClientApi.visit(line, (style, text) -> {
            styles.add(style);
            parts.add(text);
        });

        String nick = client.getUser().getName();
        List<Mention.Piece> pieces = Mention.split(parts, nick);
        if (pieces.isEmpty()) return line;

        boolean own = Mention.plain(key)
                ? isOwn(String.join("", parts), nick)
                : Mention.spokenBy(key, Arrays.stream(game.getArgs()).map(ChatMentions::text).toList(), nick);
        if (own) return line;

        MutableComponent marked = Component.empty();
        for (Mention.Piece piece : pieces) {
            Style style = styles.get(piece.part());
            marked.append(Component.literal(piece.text()).withStyle(piece.hit()
                    ? style.withColor(TextColor.fromRgb(Paint.PRIMARY & 0xFFFFFF)).withBold(true)
                    : style));
        }
        ring(client);

        return marked;
    }

    /** Num texto montado pelo servidor só dá para reconhecer a própria mensagem pelo jeito dela. */
    private static boolean isOwn(String line, String nick) {
        return OWN.takeIfOwn(line, nick, Util.getMillis()) || Mention.speaks(line, nick);
    }

    private static String text(Object argument) {
        return argument instanceof Component component ? component.getString() : String.valueOf(argument);
    }

    private static void ring(Minecraft client) {
        long now = Util.getMillis();
        if (!ScreenMod.settings().mentionSound() || now - lastSound < SOUND_EVERY_MS) return;

        lastSound = now;
        client.getSoundManager().play(ClientApi.sound(SoundEvents.NOTE_BLOCK_BELL.value(), 1.2f, 0.6f));
    }
}
