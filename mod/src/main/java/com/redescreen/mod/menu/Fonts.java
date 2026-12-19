package com.redescreen.mod.menu;

import com.redescreen.mod.ScreenMod;
import net.minecraft.client.gui.Font;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/**
 * As letras do painel (Plus Jakarta Sans) dentro do jogo. O jogo desenha fonte
 * sem suavizar, então cada tamanho existe uma vez por escala de GUI: assim cada
 * pixel da letra cai num pixel da janela.
 */
public final class Fonts {

    public enum Face {
        BODY("body", 9),
        BOLD("bold", 9),
        SMALL("small", 8),
        TITLE("title", 13),
        NUMBER("number", 16);

        private final Style[] styles = new Style[MAX_SCALE];

        private final int size;

        Face(String name, int size) {
            this.size = size;
            for (int scale = 1; scale <= MAX_SCALE; scale++) {
                Identifier id = Identifier.fromNamespaceAndPath(ScreenMod.ID, name + "_" + scale);
                styles[scale - 1] = Style.EMPTY.withFont(new FontDescription.Resource(id));
            }
        }
    }

    /** Até onde existem arquivos de fonte em {@code assets/screen/font}. Acima disso vale a maior. */
    static final int MAX_SCALE = 6;

    /** O jogo põe a linha de base de toda fonte 7 pixels abaixo do {@code y} pedido. */
    private static final float BASELINE = 7f;

    /** Altura de uma maiúscula da Plus Jakarta Sans, em fração do tamanho da fonte. */
    private static final float CAP_HEIGHT = 0.7f;

    private Fonts() {
    }

    public static Style style(Face face, int scale) {
        return face.styles[Math.max(1, Math.min(MAX_SCALE, scale)) - 1];
    }

    public static MutableComponent text(Face face, int scale, String text) {
        return Component.literal(text).withStyle(style(face, scale));
    }

    public static int width(Font font, Face face, int scale, String text) {
        return font.width(text(face, scale, text));
    }

    /** O {@code y} que deixa as maiúsculas centradas numa faixa que começa em {@code top} e tem {@code height}. */
    public static int centred(Face face, int top, int height) {
        return Math.round(top + height / 2f - BASELINE + face.size * CAP_HEIGHT / 2f);
    }

    /** O {@code y} que deixa o topo das maiúsculas em {@code top}. */
    public static int below(Face face, int top) {
        return Math.round(top - BASELINE + face.size * CAP_HEIGHT);
    }

    /** O {@code y} que deixa a linha de base em {@code baseline}. */
    public static int above(int baseline) {
        return Math.round(baseline - BASELINE);
    }
}
