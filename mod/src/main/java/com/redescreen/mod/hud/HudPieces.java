package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Hex;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.HudPart;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rainbow;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Surface;
import com.redescreen.mod.core.hud.HudText;
import com.redescreen.mod.menu.Textures;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.Font;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ItemStack;

/**
 * As peças do HUD, na fonte do jogo. A fonte do menu não serve aqui: ela vira
 * uma textura por texto, e estes números mudam o tempo todo.
 */
final class HudPieces {

    /** Uma peça pronta para pintar; o tamanho é em pixels de GUI. */
    interface Piece {
        int width();

        int height();

        void paint(Frame graphics, int x, int y);
    }

    /** Um trecho de uma linha, com a cor dele. */
    private record Word(String text, int color) {
    }

    /** As cores de uma peça: a do que se lê e a do que acompanha. */
    private record Tint(int main, int detail) {

        static Tint of(HudItem item) {
            Settings settings = ScreenMod.settings();

            return new Tint(settings.color(item, HudPart.MAIN), settings.color(item, HudPart.DETAIL));
        }
    }

    /** {@code icon} é {@code null} nas linhas só de texto; {@code end} fica encostado na direita, ou é {@code null}. */
    private record Line(Identifier icon, List<Word> words, Word end) {
    }

    /** {@code stack} é {@code null} no exemplo: sem mundo aberto nem todo item pode ser criado. {@code left} vai de 0 a 1. */
    private record Worn(ItemStack stack, Identifier sample, String text, double left) {
    }

    private static final int LINE = 11;

    private static final int PAD = 3;

    private static final int END_GAP = 8;

    private static final int ICON = 9;

    private static final int MAX_EFFECTS = 6;

    /** Abaixo disso o tempo de um efeito fica vermelho. */
    private static final int ENDING_TICKS = 200;

    private static final int ARMOR_ROW = 17;

    private static final int WEAR = 23;

    private static final int KEY = 18;

    private static final int KEY_GAP = 2;

    private static final int BAR = 13;

    private static final List<EquipmentSlot> ARMOR = List.of(EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET);

    private HudPieces() {
    }

    /** O que a peça mostra agora, ou {@code null} se não há nada para mostrar. */
    static Piece live(HudItem item, Minecraft client) {
        LocalPlayer player = client.player;
        if (player == null) return null;

        Tint tint = Tint.of(item);

        return switch (item) {
            case FPS -> line(client.font, fps(client.getFps(), tint));
            case PING -> ping(client, player, tint);
            // O servidor pode pedir para esconder as coordenadas do F3; aqui vale o mesmo pedido.
            case COORDS -> player.isReducedDebugInfo() ? null : line(client.font, coords(player.getX(), player.getY(), player.getZ(), tint));
            case ARMOR -> armor(client.font, player, tint);
            case EFFECTS -> effects(client.font, player, tint);
            case KEYS -> new Keys(client.font, client.options, false, tint);
        };
    }

    /** Um exemplo da peça, para arrumar o HUD sem depender do que está acontecendo no jogo. */
    static Piece sample(HudItem item, Minecraft client) {
        Tint tint = Tint.of(item);

        return switch (item) {
            case FPS -> line(client.font, fps(120, tint));
            case PING -> line(client.font, latency(35, tint));
            case COORDS -> line(client.font, coords(128, 64, -256, tint));
            case ARMOR -> new Armor(client.font, List.of(
                    example("diamond_helmet", 363, 363), example("diamond_chestplate", 460, 528),
                    example("iron_leggings", 96, 225), example("iron_boots", 20, 195),
                    example("diamond_pickaxe", 1300, 1561)), tint);
            case EFFECTS -> new Lines(client.font, List.of(
                    effect(Identifier.withDefaultNamespace("speed"), "Velocidade", 1, 83 * 20, tint),
                    effect(Identifier.withDefaultNamespace("strength"), "Força", 0, 45 * 20, tint)));
            case KEYS -> new Keys(client.font, client.options, true, tint);
        };
    }

    /** Uma cor que avisa de um problema vale mais que a escolhida pelo jogador. */
    private static int unlessWarning(int state, int chosen) {
        return state == Paint.GOOD ? chosen : state;
    }

    private static List<Word> fps(int fps, Tint tint) {
        return List.of(new Word("" + fps, tint.main), new Word(" FPS", tint.detail));
    }

    private static List<Word> latency(int ms, Tint tint) {
        return List.of(new Word("" + ms, unlessWarning(HudText.latencyColor(ms), tint.main)), new Word(" ms", tint.detail));
    }

    private static List<Word> coords(double x, double y, double z, Tint tint) {
        return List.of(new Word("X ", tint.detail), new Word(HudText.block(x), tint.main), new Word("  Y ", tint.detail), new Word(HudText.block(y), tint.main),
                new Word("  Z ", tint.detail), new Word(HudText.block(z), tint.main));
    }

    private static Piece ping(Minecraft client, LocalPlayer player, Tint tint) {
        ClientPacketListener connection = client.getConnection();
        if (connection == null || client.hasSingleplayerServer()) return null;

        PlayerInfo info = connection.getPlayerInfo(player.getUUID());

        return info == null ? null : line(client.font, latency(info.getLatency(), tint));
    }

    private static Piece armor(Font font, LocalPlayer player, Tint tint) {
        List<Worn> worn = new ArrayList<>();
        for (EquipmentSlot slot : ARMOR) {
            ItemStack stack = player.getItemBySlot(slot);
            if (stack.isEmpty()) continue;

            worn.add(stack.isDamageableItem()
                    ? worn(stack, null, stack.getMaxDamage() - stack.getDamageValue(), stack.getMaxDamage())
                    : new Worn(stack, null, "", 1));
        }

        // A ferramenta na mão entra na lista só se gasta; um bloco ou uma comida não tem o que contar.
        ItemStack held = player.getMainHandItem();
        if (held.isDamageableItem()) worn.add(worn(held, null, held.getMaxDamage() - held.getDamageValue(), held.getMaxDamage()));

        return worn.isEmpty() ? null : new Armor(font, worn, tint);
    }

    private static Worn example(String item, int left, int max) {
        return worn(null, Identifier.withDefaultNamespace("textures/item/" + item + ".png"), left, max);
    }

    private static Worn worn(ItemStack stack, Identifier sample, int left, int max) {
        return new Worn(stack, sample, HudText.durability(max - left, max), max <= 0 ? 0 : Math.clamp((double) left / max, 0, 1));
    }

    private static Piece effects(Font font, LocalPlayer player, Tint tint) {
        List<Line> lines = player.getActiveEffects().stream()
                .filter(MobEffectInstance::showIcon)
                .sorted(Comparator.comparingInt(effect -> effect.isInfiniteDuration() ? Integer.MAX_VALUE : effect.getDuration()))
                .limit(MAX_EFFECTS)
                .map(effect -> effect(
                        effect.getEffect().unwrapKey().map(key -> key.identifier()).orElse(null),
                        effect.getEffect().value().getDisplayName().getString(), effect.getAmplifier(),
                        effect.isInfiniteDuration() ? -1 : effect.getDuration(), tint))
                .toList();

        return lines.isEmpty() ? null : new Lines(font, lines);
    }

    private static Line effect(Identifier id, String name, int amplifier, int ticks, Tint tint) {
        String level = HudText.level(amplifier);

        return new Line(id == null ? null : Identifier.fromNamespaceAndPath(id.getNamespace(), "textures/mob_effect/" + id.getPath() + ".png"), List.of(
                new Word(name + (level.isEmpty() ? "" : " " + level), tint.main)),
                new Word(HudText.duration(ticks), ticks >= 0 && ticks <= ENDING_TICKS ? Paint.BAD : tint.detail));
    }

    private static Piece line(Font font, List<Word> words) {
        return new Lines(font, List.of(new Line(null, words, null)));
    }

    private static void text(Frame graphics, Font font, String text, int x, int y, int color, boolean shadow) {
        if (color != Rainbow.RGB) {
            graphics.drawString(font, Component.literal(text), x, y, color, shadow);
            return;
        }

        // A onda passa por dentro do texto, então cada letra tem a sua cor.
        int at = x;
        for (int point : text.codePoints().toArray()) {
            String letter = Character.toString(point);
            graphics.drawString(font, Component.literal(letter), at, y, now(color, at), shadow);
            at += font.width(letter);
        }
    }

    private static int now(int color, int x) {
        return Rainbow.at(color, Util.getMillis(), x);
    }

    /** Uma imagem que já é do jogo, inteira. */
    private static void picture(Frame graphics, Identifier id, int x, int y, int side) {
        graphics.blit(new Textures.Entry(id, "", side, side), x, y, side, side, 0xFFFFFFFF);
    }

    /** Uma placa sem os quatro cantos. */
    private static void plate(Frame graphics, int x, int y, int w, int h, int color) {
        graphics.raw().fill(x + 1, y, x + w - 1, y + 1, color);
        graphics.raw().fill(x, y + 1, x + w, y + h - 1, color);
        graphics.raw().fill(x + 1, y + h - 1, x + w - 1, y + h, color);
    }

    private record Lines(Font font, List<Line> lines) implements Piece {

        @Override
        public int width() {
            return lines.stream().mapToInt(this::width).max().orElse(0) + PAD * 2 - 1;
        }

        private int width(Line line) {
            return (line.icon == null ? 0 : ICON + 3) + line.words.stream().mapToInt(word -> font.width(word.text)).sum()
                    + (line.end == null ? 0 : END_GAP + font.width(line.end.text));
        }

        @Override
        public int height() {
            return lines.size() * LINE + 1;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            plate(graphics, x, y, width(), height(), Paint.VEIL);
            for (int i = 0; i < lines.size(); i++) {
                Line line = lines.get(i);
                int top = y + 2 + i * LINE;
                int at = x + PAD;

                if (line.icon != null) {
                    picture(graphics, line.icon, at, top - 1, ICON);
                    at += ICON + 3;
                }
                for (Word word : line.words) {
                    text(graphics, font, word.text, at, top, word.color, true);
                    at += font.width(word.text);
                }
                if (line.end != null) text(graphics, font, line.end.text, x + width() - PAD + 1 - font.width(line.end.text), top, line.end.color, true);
            }
        }
    }

    private record Armor(Font font, List<Worn> worn, Tint tint) implements Piece {

        @Override
        public int width() {
            return worn.stream().allMatch(piece -> piece.text.isEmpty()) ? 18 : 20 + Math.max(WEAR, font.width("100%")) + PAD;
        }

        @Override
        public int height() {
            return worn.size() * ARMOR_ROW + 1;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            plate(graphics, x, y, width(), height(), Paint.VEIL);
            for (int i = 0; i < worn.size(); i++) {
                Worn piece = worn.get(i);
                int top = y + 1 + i * ARMOR_ROW;

                if (piece.stack == null) picture(graphics, piece.sample, x + 1, top, 16);
                else graphics.item(piece.stack, x + 1, top);
                if (piece.text.isEmpty()) continue;

                int color = HudText.wearColor(piece.left);
                int bar = x + 20;
                text(graphics, font, piece.text, bar, top + 2, unlessWarning(color, tint.main), true);
                graphics.raw().fill(bar, top + 12, bar + WEAR, top + 14, 0xC0000000);
                graphics.raw().fill(bar, top + 12, bar + (int) Math.ceil(WEAR * piece.left), top + 14, now(unlessWarning(color, tint.detail), bar));
            }
        }
    }

    /** No exemplo a tecla de andar aparece apertada, para mostrar o que a peça faz. */
    private record Keys(Font font, Options options, boolean sample, Tint tint) implements Piece {

        private static final int LIT_ALPHA = 0xE6000000;

        /** O quanto a base da tecla apertada é mais escura que ela. */
        private static final double LIT_SHADE = 0.28;

        private static final int FOOT = 0x60000000;

        private static final int EDGE = 0x38FFFFFF;

        private static final int SPACE = 9;

        @Override
        public int width() {
            return KEY * 3 + KEY_GAP * 2;
        }

        @Override
        public int height() {
            return (KEY + KEY_GAP) * 2 + BAR + KEY_GAP + SPACE;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            int step = KEY + KEY_GAP;
            int half = (width() - KEY_GAP) / 2;

            key(graphics, options.keyUp, x + step, y);
            key(graphics, options.keyLeft, x, y + step);
            key(graphics, options.keyDown, x + step, y + step);
            key(graphics, options.keyRight, x + step * 2, y + step);
            button(graphics, options.keyAttack, "Esq", x, y + step * 2, half);
            button(graphics, options.keyUse, "Dir", x + half + KEY_GAP, y + step * 2, half);

            int space = y + step * 2 + BAR + KEY_GAP;
            block(graphics, options.keyJump, x, space, width(), SPACE);
            graphics.raw().fill(x + 18, space + 3, x + width() - 18, space + 4, now(ink(options.keyJump), x));
        }

        private boolean down(KeyMapping key) {
            return key.isDown() || sample && key == options.keyUp;
        }

        private int ink(KeyMapping key) {
            if (!down(key)) return tint.main;

            // As cores da onda são todas claras; escolher a cada quadro faria a letra piscar.
            return tint.detail == Rainbow.RGB ? Paint.ON_PRIMARY : Hex.inkOn(tint.detail);
        }

        private void key(Frame graphics, KeyMapping key, int x, int y) {
            block(graphics, key, x, y, KEY, KEY);
            label(graphics, key, key.getTranslatedKeyMessage().getString(), x, y + 4, KEY);
        }

        /** Um botão do mouse. Se o jogador trocou por outra tecla, vale o nome dela. */
        private void button(Frame graphics, KeyMapping key, String name, int x, int y, int w) {
            block(graphics, key, x, y, w, BAR);
            label(graphics, key, key.isDefault() ? name : key.getTranslatedKeyMessage().getString(), x, y + 2, w);
        }

        private void label(Frame graphics, KeyMapping key, String name, int x, int y, int w) {
            String label = font.plainSubstrByWidth(name, w - 2);
            int at = x + (w - font.width(label) + 1) / 2;
            text(graphics, font, label, at, y, ink(key), !down(key));
        }

        private void block(Frame graphics, KeyMapping key, int x, int y, int w, int h) {
            boolean lit = down(key);
            int color = now(tint.detail, x);
            plate(graphics, x, y, w, h, lit ? LIT_ALPHA | color & 0xFFFFFF : Paint.VEIL);
            graphics.raw().fill(x + 1, y + h - 2, x + w - 1, y + h, lit ? LIT_ALPHA | Surface.mix(color, 0xFF000000, LIT_SHADE) & 0xFFFFFF : FOOT);
            if (!lit) graphics.raw().fill(x + 1, y, x + w - 1, y + 1, EDGE);
        }
    }
}
