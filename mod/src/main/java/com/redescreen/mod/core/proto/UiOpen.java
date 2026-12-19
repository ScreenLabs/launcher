package com.redescreen.mod.core.proto;

import java.util.List;
import java.util.UUID;

/**
 * Uma tela que o servidor mandou abrir, já achatada: o plugin fez o layout em pixels e aqui só
 * chega o que pintar e onde clicar. Posições são relativas ao canto de cima da tela.
 *
 * @param token identifica este desenho; volta junto com o clique
 * @param escape se Esc fecha
 * @param title título (sem runs = sem título)
 * @param fonts tabela de fontes do pack; ordens e runs apontam para ela pelo índice
 * @param ops o que pintar, na ordem
 * @param boxes caixas que acendem junto com uma área (grupos de hover)
 * @param hotspots áreas clicáveis; a primeira que contém o ponto ganha
 */
public record UiOpen(
    long token,
    boolean escape,
    Line title,
    int width,
    int height,
    List<String> fonts,
    List<Op> ops,
    List<Box> boxes,
    List<Hotspot> hotspots) {

    public sealed interface Op permits Glyphs, Fill, Head, Item, Sprite {}

    /** Texto ou arte: caracteres de uma fonte do pack com o topo em {@code y}. */
    public record Glyphs(int x, int y, int font, String text, int color, boolean bold, boolean shadow) implements Op {}

    public record Fill(int x, int y, int w, int h, int color) implements Op {}

    /** Rosto de um jogador; cada campo pode faltar ({@code null}). */
    public record Head(int x, int y, int size, String name, UUID id, String skin, String signature) implements Op {}

    /**
     * Item de 16 px. {@code tint} e {@code fallback} podem faltar; a reserva é o glyph que o pack
     * tem para o mesmo item, usado quando o cliente não consegue pintar o item de verdade.
     */
    public record Item(int x, int y, String id, String model, boolean glint, Integer tint, Fallback fallback) implements Op {}

    public record Sprite(int x, int y, String atlas, String sprite) implements Op {}

    public record Fallback(int font, String text, int color) {}

    public record Box(int x, int y, int w, int h) {}

    public enum Kind {
        CALLBACK,
        RUN_COMMAND,
        SUGGEST_COMMAND,
        OPEN_URL,
        COPY
    }

    /**
     * @param value comando, link ou texto, conforme o tipo (vazio para callback)
     * @param group índice da caixa que acende junto, ou -1
     */
    public record Hotspot(int x, int y, int w, int h, Kind kind, String value, int group, List<Line> tooltip) {

        public boolean contains(double px, double py) {
            return px >= x && px < x + w && py >= y && py < y + h;
        }
    }

    public record Line(List<Run> runs) {}

    /**
     * @param translate o texto é uma chave de tradução do cliente
     * @param color cor ARGB, ou {@code null} para a padrão
     * @param font índice na tabela de fontes, ou -1 para a fonte padrão
     * @param args argumentos da tradução, uma linha cada; vazio quando o texto não é uma chave
     */
    public record Run(
        String text,
        boolean translate,
        Integer color,
        int font,
        boolean bold,
        boolean italic,
        boolean underlined,
        boolean strikethrough,
        boolean obfuscated,
        List<Line> args) {}
}
