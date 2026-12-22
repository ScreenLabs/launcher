package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.SlimeMood.Face;
import com.redescreen.mod.core.Surface;
import java.util.function.Supplier;
import net.minecraft.resources.Identifier;

/** As imagens em pixel art das telas do Péricles, na tela do jogo. */
public final class Art {

    private static final Identifier PERICLES = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/pericles.png");

    /** Lado de cada quadro da arte do Péricles. */
    public static final int SLIME = 32;

    /** A linha do corpo que some quando ele se achata: fica abaixo do rosto. */
    private static final int SOFT_ROW = 23;

    private static Surface pericles;

    private Art() {
    }

    public static void draw(Frame graphics, Textures.Entry texture, int x, int y) {
        graphics.blit(texture, x, y, texture.width(), texture.height(), 0xFFFFFFFF);
    }

    /** Uma peça de {@link Chrome} do tamanho de {@code where}. {@code kind} diz qual, para não pintar de novo. */
    public static void plate(Frame graphics, Textures textures, String kind, Rect where, Supplier<Surface> painter) {
        draw(graphics, textures.get(kind + "/" + where.w() + "x" + where.h(), painter), where.x(), where.y());
    }

    public static Textures.Entry icon(Textures textures, Icon icon) {
        return textures.get("icon/" + icon, () -> icon.surface(1));
    }

    public static void icon(Frame graphics, Textures textures, Icon icon, int x, int y, int pixel) {
        graphics.blit(icon(textures, icon), x, y, icon.width() * pixel, icon.height() * pixel, 0xFFFFFFFF);
    }

    /** Um quadro do Péricles, mais baixo em {@code squash} pixels da arte e sempre com os pés no mesmo lugar. */
    public static Textures.Entry slime(Textures textures, Face face, int squash) {
        return textures.get("slime/" + face + "/" + squash, () -> {
            if (pericles == null) pericles = Textures.read(PERICLES);

            Surface frame = pericles.part(face.ordinal() * SLIME, 0, SLIME, SLIME);
            if (squash == 0) return frame;

            Surface low = new Surface(SLIME, SLIME);
            low.draw(frame.part(0, 0, SLIME, SOFT_ROW), 0, squash);
            low.draw(frame.part(0, SOFT_ROW + squash, SLIME, SLIME - SOFT_ROW - squash), 0, SOFT_ROW + squash);

            return low;
        });
    }

    /** Desenha com {@code (x, y)} virando a origem e tudo ampliado por {@code factor}. */
    public static void scaled(Frame graphics, float x, float y, float factor, Runnable painter) {
        graphics.raw().pose().pushMatrix();
        try {
            graphics.raw().pose().translate(x, y);
            graphics.raw().pose().scale(factor, factor);
            painter.run();
        } finally {
            graphics.raw().pose().popMatrix();
        }
    }

    /** De 0 a 1 em {@code length} ms, rápido no começo e devagar no fim. */
    public static float ease(long since, long length) {
        float left = 1 - Math.clamp((float) since / length, 0f, 1f);

        return 1 - left * left * left;
    }
}
