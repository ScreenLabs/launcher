package com.redescreen.mod.menu;

import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Surface;
import java.awt.Color;
import java.awt.FontFormatException;
import java.awt.RenderingHints;
import java.awt.font.FontRenderContext;
import java.awt.image.BufferedImage;
import java.io.IOException;
import net.minecraft.client.gui.Font;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/** Plus Jakarta Sans suavizada na resolução da janela, com fallback para a fonte do jogo. */
public final class Fonts {

    public enum Face {
        BODY("body", 9),
        BOLD("bold", 9),
        SMALL("small", 8),
        TITLE("title", 13);

        private final Style[] styles = new Style[MAX_SCALE];

        private final int size;
        private final java.awt.Font smooth;

        Face(String name, int size) {
            this.size = size;
            smooth = load(name.equals("body") || name.equals("small") ? "medium" : "bold", size);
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

    private static final FontRenderContext METRICS = new FontRenderContext(null, true, true);

    private static java.awt.Font load(String weight, int size) {
        String path = "/assets/screen/font/jakarta_" + weight + ".ttf";
        try (var stream = Fonts.class.getResourceAsStream(path)) {
            if (stream == null) return null;
            return java.awt.Font.createFont(java.awt.Font.TRUETYPE_FONT, stream).deriveFont((float) size);
        } catch (IOException | FontFormatException error) {
            ScreenMod.LOGGER.warn("Não foi possível carregar {}", path, error);
            return null;
        }
    }

    private static boolean supported(Face face, String text) {
        return face.smooth != null && face.smooth.canDisplayUpTo(text) == -1;
    }

    public static int width(Font font, Face face, int scale, String text) {
        if (supported(face, text)) return (int) Math.ceil(face.smooth.getStringBounds(text, METRICS).getWidth());
        return font.width(text(face, scale, text));
    }

    public static void draw(Frame graphics, Textures textures, Font font, Face face, int scale, String label, int x, int y, int color) {
        if (label.isEmpty()) return;
        if (!supported(face, label)) {
            graphics.drawString(font, text(face, scale, label), x, y, color, false);
            return;
        }
        int w = width(font, face, scale, label) + 4;
        int h = face.size * 2;
        int factor = Math.min(MAX_SCALE, Math.min(scale, Surface.MAX_SIDE / w));
        if (factor < 1) return;
        var texture = textures.get("text/" + face + "/" + factor + "/" + label,
                () -> raster(face, label, w, h, factor));
        graphics.blit(texture, x - 2, y + (int) BASELINE - face.size, w, h, color);
    }

    private static Surface raster(Face face, String label, int w, int h, int scale) {
        BufferedImage image = new BufferedImage(w * scale, h * scale, BufferedImage.TYPE_INT_ARGB);
        var g = image.createGraphics();
        try {
            g.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);
            g.scale(scale, scale);
            g.setFont(face.smooth);
            g.setColor(Color.WHITE);
            g.drawString(label, 2, face.size);
        } finally {
            g.dispose();
        }
        return Surface.of(w * scale, h * scale, image.getRGB(0, 0, w * scale, h * scale, null, 0, w * scale));
    }

    /** O {@code y} que deixa as maiúsculas centradas numa faixa que começa em {@code top} e tem {@code height}. */
    public static int centred(Face face, int top, int height) {
        return Math.round(top + height / 2f - BASELINE + face.size * CAP_HEIGHT / 2f);
    }

    /** O {@code y} que deixa o topo das maiúsculas em {@code top}. */
    public static int below(Face face, int top) {
        return Math.round(top - BASELINE + face.size * CAP_HEIGHT);
    }

}
