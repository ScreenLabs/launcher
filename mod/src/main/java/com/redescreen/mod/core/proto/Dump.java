package com.redescreen.mod.core.proto;

import com.redescreen.mod.core.proto.UiOpen.Box;
import com.redescreen.mod.core.proto.UiOpen.Hotspot;
import com.redescreen.mod.core.proto.UiOpen.Line;
import com.redescreen.mod.core.proto.UiOpen.Op;
import com.redescreen.mod.core.proto.UiOpen.Run;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.StringJoiner;

/**
 * Uma tela lida, em texto. É o mesmo despejo que o plugin escreve a partir dos bytes que mandou
 * ({@code ModDump}); comparar os dois é como os testes provam que os lados leem igual.
 */
public final class Dump {

    private Dump() {}

    public static String of(UiOpen open) {
        StringBuilder out = new StringBuilder();
        out.append("open token=").append(open.token())
            .append(" escape=").append(open.escape())
            .append(" size=").append(open.width()).append('x').append(open.height()).append('\n');
        if (!open.title().runs().isEmpty()) {
            out.append("title ").append(line(open.title())).append('\n');
        }
        for (int i = 0; i < open.fonts().size(); i++) {
            out.append("font ").append(i).append(' ').append(open.fonts().get(i)).append('\n');
        }
        for (Op op : open.ops()) {
            out.append(op(op)).append('\n');
        }
        for (int i = 0; i < open.boxes().size(); i++) {
            Box box = open.boxes().get(i);
            out.append("box ").append(i).append(' ').append(at(box.x(), box.y())).append(' ').append(size(box.w(), box.h())).append('\n');
        }
        for (int i = 0; i < open.hotspots().size(); i++) {
            Hotspot hotspot = open.hotspots().get(i);
            out.append("hotspot ").append(i).append(' ').append(at(hotspot.x(), hotspot.y())).append(' ').append(size(hotspot.w(), hotspot.h()))
                .append(" kind=").append(hotspot.kind().name().toLowerCase(Locale.ROOT))
                .append(" value=").append(quote(hotspot.value()))
                .append(" group=").append(hotspot.group() < 0 ? "-" : Integer.toString(hotspot.group()))
                .append(" tooltip=").append(hotspot.tooltip().size()).append('\n');
            for (Line line : hotspot.tooltip()) {
                out.append("  line ").append(line(line)).append('\n');
            }
        }
        return out.toString();
    }

    private static String op(Op op) {
        return switch (op) {
            case UiOpen.Glyphs glyphs -> "glyphs " + at(glyphs.x(), glyphs.y())
                + " font=" + glyphs.font()
                + " color=" + hex(glyphs.color())
                + " bold=" + bit(glyphs.bold())
                + " shadow=" + bit(glyphs.shadow())
                + " text=" + points(glyphs.text(), " ");
            case UiOpen.Fill fill -> "rect " + at(fill.x(), fill.y()) + " " + size(fill.w(), fill.h()) + " color=" + hex(fill.color());
            case UiOpen.Head head -> "head " + at(head.x(), head.y())
                + " size=" + head.size()
                + " name=" + (head.name() == null ? "-" : head.name())
                + " id=" + (head.id() == null ? "-" : head.id().toString())
                + " skin=" + (head.skin() == null ? "-" : sha(head.skin()))
                + " signed=" + bit(head.signature() != null);
            case UiOpen.Item item -> "item " + at(item.x(), item.y())
                + " id=" + item.id()
                + " model=" + (item.model() == null ? "-" : item.model())
                + " glint=" + bit(item.glint())
                + " tint=" + (item.tint() == null ? "-" : hex(item.tint()))
                + " fallback=" + (item.fallback() == null
                    ? "-"
                    : item.fallback().font() + ":" + points(item.fallback().text(), ",") + ":" + hex(item.fallback().color()));
            case UiOpen.Sprite sprite -> "sprite " + at(sprite.x(), sprite.y()) + " atlas=" + sprite.atlas() + " sprite=" + sprite.sprite();
        };
    }

    private static String line(Line line) {
        if (line.runs().isEmpty()) {
            return "-";
        }
        StringJoiner joined = new StringJoiner(" | ");
        for (Run run : line.runs()) {
            StringBuilder style = new StringBuilder();
            if (run.bold()) style.append('b');
            if (run.italic()) style.append('i');
            if (run.underlined()) style.append('u');
            if (run.strikethrough()) style.append('s');
            if (run.obfuscated()) style.append('o');
            if (run.translate()) style.append('T');
            if (run.color() != null) style.append('#').append(hex(run.color()));
            if (run.font() >= 0) style.append('@').append(run.font());
            joined.add((style.isEmpty() ? quote(run.text()) : style + " " + quote(run.text())) + args(run));
        }
        return joined.toString();
    }

    private static String args(Run run) {
        if (run.args().isEmpty()) {
            return "";
        }
        StringJoiner joined = new StringJoiner("; ", "(", ")");
        for (Line arg : run.args()) {
            joined.add(line(arg));
        }
        return joined.toString();
    }

    private static String at(int x, int y) {
        return x + "," + y;
    }

    private static String size(int w, int h) {
        return w + "x" + h;
    }

    private static int bit(boolean flag) {
        return flag ? 1 : 0;
    }

    private static String hex(int color) {
        return String.format(Locale.ROOT, "%08X", color);
    }

    private static String points(String text, String separator) {
        if (text.isEmpty()) {
            return "-";
        }
        StringJoiner joined = new StringJoiner(separator);
        text.codePoints().forEach(point -> joined.add(String.format(Locale.ROOT, "U+%04X", point)));
        return joined.toString();
    }

    private static String quote(String text) {
        return "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n").replace("\r", "\\r") + "\"";
    }

    private static String sha(String text) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-1").digest(text.getBytes(StandardCharsets.UTF_8));
            StringBuilder out = new StringBuilder();
            for (int i = 0; i < 4; i++) {
                out.append(String.format(Locale.ROOT, "%02x", digest[i] & 0xFF));
            }
            return out.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
