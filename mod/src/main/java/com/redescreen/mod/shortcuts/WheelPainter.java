package com.redescreen.mod.shortcuts;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.SlimeMood;
import com.redescreen.mod.core.Wheel;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import java.util.List;
import net.minecraft.world.item.ItemStack;

/** O desenho da roda de atalhos, igual no jogo e na tela que edita ela. */
public final class WheelPainter {

    /** Uma fatia. {@code item} é {@code null} sem ícone; {@code faint} é a que não pode ser usada: com ícone, ela ganha um sinal. */
    public record Slice(String label, ItemStack item, boolean faint) {
    }

    /** Com mais fatias que isso o nome não cabe embaixo do ícone. */
    private static final int MAX_LABELS = 6;

    private static final int LABEL_WIDTH = 46;

    /** Nas fatias dos lados o anel tem só 40 de largura. */
    private static final int SIDE_LABEL = 39;

    /** Ficam entre uma abertura e outra: pintar os anéis levaria quase um quadro cada vez que a roda abre. */
    private static final Textures TEXTURES = new Textures();

    private WheelPainter() {
    }

    /** Envia tudo antes das letras para evitar cores trocadas no Vulkan. */
    public static void prepare(int count) {
        for (int i = -1; i < count; i++) if (count > 0) ring(count, i);
        for (SlimeMood.Face face : SlimeMood.Face.values()) Art.slime(TEXTURES, face, 0);
    }

    private static Textures.Entry ring(int count, int lit) {
        return TEXTURES.get("ring/" + count + "/" + lit, () -> Chrome.wheel(count, lit));
    }

    /** A roda com o centro na origem. */
    public static void paint(Frame graphics, ButtonHost host, List<Slice> slices, int lit, SlimeMood.Face face) {
        if (!slices.isEmpty()) Art.draw(graphics, ring(slices.size(), lit), -Wheel.SIZE / 2, -Wheel.SIZE / 2);
        Art.draw(graphics, Art.slime(TEXTURES, face, 0), -Art.SLIME / 2, -Art.SLIME / 2);

        boolean labels = slices.size() <= MAX_LABELS;
        for (int i = 0; i < slices.size(); i++) {
            Slice slice = slices.get(i);
            int[] at = Wheel.spot(i, slices.size(), Wheel.ICONS);

            if (slice.item != null) {
                Art.scaled(graphics, at[0], at[1] - (labels ? 7 : 0), itemScale(host), () -> graphics.item(slice.item, -8, -8));
            }
            if (slice.item != null && slice.faint) Fonts.draw(graphics, host.textures(), host.font(), Fonts.Face.BOLD, host.scale(), "!", at[0] + 9,
                    Fonts.centred(Fonts.Face.BOLD, at[1] - (labels ? 15 : 8), 10), i == lit ? Paint.ON_PRIMARY : Paint.WARN);
            if (!labels && slice.item != null) continue;

            String label = Ellipsis.fit(slice.label, text -> width(host, text), Math.abs(at[0]) > Math.abs(at[1]) ? SIDE_LABEL : LABEL_WIDTH);
            Fonts.draw(graphics, host.textures(), host.font(), Fonts.Face.SMALL, host.scale(), label, at[0] - width(host, label) / 2,
                    Fonts.centred(Fonts.Face.SMALL, at[1] + (slice.item == null ? -5 : 6), 10),
                    i == lit ? Paint.ON_PRIMARY : slice.faint ? Paint.FAINT : Paint.INK);
        }
    }

    /** O ícone é um pixel de tela maior que no inventário, sem deixar de ser inteiro. */
    public static float itemScale(ButtonHost host) {
        return (host.scale() + 1f) / host.scale();
    }

    private static int width(ButtonHost host, String text) {
        return Fonts.width(host.font(), Fonts.Face.SMALL, host.scale(), text);
    }
}
