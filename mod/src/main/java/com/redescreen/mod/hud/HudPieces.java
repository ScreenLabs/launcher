package com.redescreen.mod.hud;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.hud.HudText;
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

    private static final int PLATE = 0x80101014;

    private static final int LIT = 0xB3FF9F1A;

    private static final int LINE = 10;

    private static final int PAD = 3;

    private static final int MAX_EFFECTS = 6;

    private static final int ARMOR_ROW = 17;

    private static final int KEY = 18;

    private static final int KEY_GAP = 2;

    private static final int BAR = 8;

    private static final List<EquipmentSlot> ARMOR = List.of(EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET);

    private HudPieces() {
    }

    /** O que a peça mostra agora, ou {@code null} se não há nada para mostrar. */
    static Piece live(HudItem item, Minecraft client) {
        LocalPlayer player = client.player;
        if (player == null) return null;

        return switch (item) {
            case FPS -> lines(client.font, List.of(client.getFps() + " FPS"));
            case PING -> ping(client, player);
            // O servidor pode pedir para esconder as coordenadas do F3; aqui vale o mesmo pedido.
            case COORDS -> player.isReducedDebugInfo() ? null
                    : lines(client.font, List.of(HudText.coords(player.getX(), player.getY(), player.getZ())));
            case ARMOR -> armor(client.font, player);
            case EFFECTS -> effects(client.font, player);
            case KEYS -> new Keys(client.font, client.options);
        };
    }

    /** Um exemplo da peça, para arrumar o HUD sem depender do que está acontecendo no jogo. */
    static Piece sample(HudItem item, Minecraft client) {
        return switch (item) {
            case FPS -> lines(client.font, List.of("120 FPS"));
            case PING -> lines(client.font, List.of("35 ms"));
            case COORDS -> lines(client.font, List.of("128 64 -256"));
            case ARMOR -> new Armor(client.font, List.of(new Worn(null, "100%"), new Worn(null, "87%"), new Worn(null, "64%"), new Worn(null, "9%")));
            case EFFECTS -> lines(client.font, List.of("Velocidade II 1:23", "Força 0:45"));
            case KEYS -> new Keys(client.font, client.options);
        };
    }

    private static Piece ping(Minecraft client, LocalPlayer player) {
        ClientPacketListener connection = client.getConnection();
        if (connection == null || client.hasSingleplayerServer()) return null;

        PlayerInfo info = connection.getPlayerInfo(player.getUUID());

        return info == null ? null : lines(client.font, List.of(info.getLatency() + " ms"));
    }

    private static Piece armor(Font font, LocalPlayer player) {
        List<Worn> worn = new ArrayList<>();
        for (EquipmentSlot slot : ARMOR) {
            ItemStack stack = player.getItemBySlot(slot);
            if (!stack.isEmpty()) worn.add(new Worn(stack, stack.isDamageableItem() ? HudText.durability(stack.getDamageValue(), stack.getMaxDamage()) : ""));
        }

        return worn.isEmpty() ? null : new Armor(font, worn);
    }

    private static Piece effects(Font font, LocalPlayer player) {
        List<String> lines = player.getActiveEffects().stream()
                .filter(MobEffectInstance::showIcon)
                .sorted(Comparator.comparingInt(effect -> effect.isInfiniteDuration() ? Integer.MAX_VALUE : effect.getDuration()))
                .limit(MAX_EFFECTS)
                .map(HudPieces::effect)
                .toList();

        return lines.isEmpty() ? null : lines(font, lines);
    }

    private static String effect(MobEffectInstance effect) {
        String level = HudText.level(effect.getAmplifier());

        return effect.getEffect().value().getDisplayName().getString()
                + (level.isEmpty() ? "" : " " + level)
                + " " + HudText.duration(effect.isInfiniteDuration() ? -1 : effect.getDuration());
    }

    private static Piece lines(Font font, List<String> lines) {
        return new Lines(font, lines);
    }

    private static void text(Frame graphics, Font font, String text, int x, int y) {
        graphics.drawString(font, Component.literal(text), x, y, Paint.INK, true);
    }

    private record Lines(Font font, List<String> lines) implements Piece {

        @Override
        public int width() {
            return lines.stream().mapToInt(font::width).max().orElse(0) + PAD * 2;
        }

        @Override
        public int height() {
            return lines.size() * LINE + 2;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            graphics.raw().fill(x, y, x + width(), y + height(), PLATE);
            for (int i = 0; i < lines.size(); i++) text(graphics, font, lines.get(i), x + PAD, y + 2 + i * LINE);
        }
    }

    /** {@code stack} é {@code null} no exemplo: sem mundo aberto nem todo item pode ser criado. */
    private record Worn(ItemStack stack, String left) {
    }

    private record Armor(Font font, List<Worn> worn) implements Piece {

        @Override
        public int width() {
            int text = worn.stream().mapToInt(piece -> font.width(piece.left)).max().orElse(0);

            return 18 + (text == 0 ? 0 : text + PAD);
        }

        @Override
        public int height() {
            return worn.size() * ARMOR_ROW;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            graphics.raw().fill(x, y, x + width(), y + height(), PLATE);
            for (int i = 0; i < worn.size(); i++) {
                Worn piece = worn.get(i);
                int top = y + i * ARMOR_ROW;

                if (piece.stack == null) graphics.raw().fill(x + 3, top + 3, x + 15, top + 14, Paint.MUTED);
                else graphics.item(piece.stack, x + 1, top);
                text(graphics, font, piece.left, x + 18, top + 5);
            }
        }
    }

    private record Keys(Font font, Options options) implements Piece {

        @Override
        public int width() {
            return KEY * 3 + KEY_GAP * 2;
        }

        @Override
        public int height() {
            return (KEY + KEY_GAP + BAR + KEY_GAP) * 2 - KEY_GAP;
        }

        @Override
        public void paint(Frame graphics, int x, int y) {
            int step = KEY + KEY_GAP;
            int half = (width() - KEY_GAP) / 2;

            key(graphics, options.keyUp, x + step, y);
            key(graphics, options.keyLeft, x, y + step);
            key(graphics, options.keyDown, x + step, y + step);
            key(graphics, options.keyRight, x + step * 2, y + step);
            bar(graphics, options.keyAttack, x, y + step * 2, half);
            bar(graphics, options.keyUse, x + half + KEY_GAP, y + step * 2, half);
            bar(graphics, options.keyJump, x, y + step * 2 + BAR + KEY_GAP, width());
        }

        private void key(Frame graphics, KeyMapping key, int x, int y) {
            graphics.raw().fill(x, y, x + KEY, y + KEY, key.isDown() ? LIT : PLATE);

            String label = font.plainSubstrByWidth(key.getTranslatedKeyMessage().getString(), KEY - 2);
            text(graphics, font, label, x + (KEY - font.width(label) + 1) / 2, y + 5);
        }

        private void bar(Frame graphics, KeyMapping key, int x, int y, int w) {
            graphics.raw().fill(x, y, x + w, y + BAR, key.isDown() ? LIT : PLATE);
        }
    }
}
