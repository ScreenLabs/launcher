package com.redescreen.mod.ui;

import com.redescreen.mod.core.proto.UiOpen.Line;
import com.redescreen.mod.core.proto.UiOpen.Run;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/** Linhas de texto do servidor (título, tooltip) viram componentes do jogo. */
final class Tooltips {

    private Tooltips() {}

    /** Tabela de fontes do pack; chave que não é um identificador válido vira {@code null}. */
    static FontDescription[] fonts(List<String> keys) {
        FontDescription[] fonts = new FontDescription[keys.size()];
        for (int i = 0; i < fonts.length; i++) {
            Identifier id = Identifier.tryParse(keys.get(i));
            fonts[i] = id == null ? null : new FontDescription.Resource(id);
        }
        return fonts;
    }

    static List<Component> lines(List<Line> lines, FontDescription[] fonts) {
        List<Component> out = new ArrayList<>(lines.size());
        for (Line line : lines) {
            out.add(line(line, fonts));
        }
        return out;
    }

    static Component line(Line line, FontDescription[] fonts) {
        MutableComponent out = Component.empty();
        for (Run run : line.runs()) {
            MutableComponent part = run.translate() ? Component.translatable(run.text(), args(run, fonts)) : Component.literal(run.text());
            Style style = Style.EMPTY;
            if (run.color() != null) style = style.withColor(run.color() & 0xFFFFFF);
            if (run.bold()) style = style.withBold(true);
            if (run.italic()) style = style.withItalic(true);
            if (run.underlined()) style = style.withUnderlined(true);
            if (run.strikethrough()) style = style.withStrikethrough(true);
            if (run.obfuscated()) style = style.withObfuscated(true);
            if (run.font() >= 0 && run.font() < fonts.length && fonts[run.font()] != null) style = style.withFont(fonts[run.font()]);
            out.append(part.withStyle(style));
        }
        return out;
    }

    private static Object[] args(Run run, FontDescription[] fonts) {
        Object[] args = new Object[run.args().size()];
        for (int i = 0; i < args.length; i++) {
            args[i] = line(run.args().get(i), fonts);
        }
        return args;
    }
}
