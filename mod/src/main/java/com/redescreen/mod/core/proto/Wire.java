package com.redescreen.mod.core.proto;

import com.redescreen.mod.core.proto.UiOpen.Box;
import com.redescreen.mod.core.proto.UiOpen.Fallback;
import com.redescreen.mod.core.proto.UiOpen.Hotspot;
import com.redescreen.mod.core.proto.UiOpen.Kind;
import com.redescreen.mod.core.proto.UiOpen.Line;
import com.redescreen.mod.core.proto.UiOpen.Op;
import com.redescreen.mod.core.proto.UiOpen.Run;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/**
 * O formato das mensagens trocadas com o plugin {@code resourcepack} (protocolo 1). O outro lado
 * é {@code ModWire} em {@code resourcepack-ui}; os dois são conferidos contra os mesmos arquivos
 * de amostra.
 */
public final class Wire {

    public static final int PROTOCOL = 1;

    public static final String HELLO_CHANNEL = "screen:hello";
    public static final String UI_CHANNEL = "screen:ui";

    public static final int MAX_BYTES = 262144;
    static final int MAX_FONTS = 64;
    static final int MAX_OPS = 8192;
    static final int MAX_HOTSPOTS = 1024;
    static final int MAX_BOXES = 1024;
    static final int MAX_LINES = 64;
    static final int MAX_RUNS = 64;
    static final int MAX_ARGS = 8;
    static final int MAX_DEPTH = 3;
    static final int MAX_STRING = 32767;
    static final int MAX_VERSION = 64;
    static final int MAX_WIDTH = 1024;
    static final int MAX_HEIGHT = 8192;

    /** Nenhuma posição ou tamanho passa disto, para as contas de pintura nunca estourarem. */
    static final int MAX_COORDINATE = 65536;

    private static final Kind[] KINDS = Kind.values();

    public sealed interface ServerMessage {

        record Open(UiOpen open) implements ServerMessage {}

        /** Fechar a tela; token 0 vale para qualquer tela aberta. */
        record Close(long token) implements ServerMessage {}
    }

    private Wire() {}

    public static ServerMessage read(byte[] bytes) throws ProtocolException {
        if (bytes.length > MAX_BYTES) {
            throw new ProtocolException("mensagem grande demais (" + bytes.length + " bytes)");
        }
        ByteReader in = new ByteReader(bytes);
        int type = in.u8();
        ServerMessage message = switch (type) {
            case 0 -> new ServerMessage.Open(open(in));
            case 1 -> new ServerMessage.Close(in.i64());
            default -> throw new ProtocolException("tipo de mensagem desconhecido (" + type + ")");
        };
        in.end();
        return message;
    }

    public static byte[] hello(String modVersion) {
        byte[] version = modVersion.getBytes(StandardCharsets.UTF_8);
        int length = Math.min(version.length, MAX_VERSION);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(PROTOCOL);
        out.write(length);
        out.write(version, 0, length);
        return out.toByteArray();
    }

    public static byte[] click(long token, int index) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(0);
        i64(out, token);
        int rest = index;
        while ((rest & ~0x7F) != 0) {
            out.write((rest & 0x7F) | 0x80);
            rest >>>= 7;
        }
        out.write(rest);
        return out.toByteArray();
    }

    public static byte[] closed(long token) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(1);
        i64(out, token);
        return out.toByteArray();
    }

    private static void i64(ByteArrayOutputStream out, long value) {
        for (int shift = 56; shift >= 0; shift -= 8) {
            out.write((int) (value >>> shift));
        }
    }

    private static UiOpen open(ByteReader in) throws ProtocolException {
        long token = in.i64();
        boolean escape = (in.u8() & 1) != 0;
        Line title = line(in, 0);
        int width = in.varint();
        int height = in.varint();
        if (width < 1 || width > MAX_WIDTH || height > MAX_HEIGHT) {
            throw new ProtocolException("tamanho de tela fora do limite (" + width + "x" + height + ")");
        }

        int fontCount = in.count(MAX_FONTS);
        List<String> fonts = new ArrayList<>(fontCount);
        for (int i = 0; i < fontCount; i++) {
            fonts.add(in.str(MAX_STRING));
        }
        checkFonts(title, fontCount);

        int opCount = in.count(MAX_OPS);
        List<Op> ops = new ArrayList<>(opCount);
        for (int i = 0; i < opCount; i++) {
            ops.add(op(in, fontCount));
        }

        int boxCount = in.count(MAX_BOXES);
        List<Box> boxes = new ArrayList<>(boxCount);
        for (int i = 0; i < boxCount; i++) {
            boxes.add(new Box(position(in), position(in), extent(in), extent(in)));
        }

        int hotspotCount = in.count(MAX_HOTSPOTS);
        List<Hotspot> hotspots = new ArrayList<>(hotspotCount);
        for (int i = 0; i < hotspotCount; i++) {
            hotspots.add(hotspot(in, fontCount, boxCount));
        }

        return new UiOpen(token, escape, title, width, height, List.copyOf(fonts), List.copyOf(ops), List.copyOf(boxes), List.copyOf(hotspots));
    }

    private static Op op(ByteReader in, int fonts) throws ProtocolException {
        int type = in.u8();
        return switch (type) {
            case 0 -> {
                int x = position(in);
                int y = position(in);
                int font = font(in, fonts);
                String text = in.str(MAX_STRING);
                int color = in.i32();
                int flags = in.u8();
                yield new UiOpen.Glyphs(x, y, font, text, color, (flags & 1) != 0, (flags & 2) != 0);
            }
            case 1 -> new UiOpen.Fill(position(in), position(in), extent(in), extent(in), in.i32());
            case 2 -> {
                int x = position(in);
                int y = position(in);
                int size = extent(in);
                int flags = in.u8();
                String name = (flags & 1) != 0 ? in.str(MAX_STRING) : null;
                UUID id = (flags & 2) != 0 ? new UUID(in.i64(), in.i64()) : null;
                String skin = (flags & 4) != 0 ? in.str(MAX_STRING) : null;
                String signature = (flags & 8) != 0 ? in.str(MAX_STRING) : null;
                yield new UiOpen.Head(x, y, size, name, id, skin, signature);
            }
            case 3 -> {
                int x = position(in);
                int y = position(in);
                String id = in.str(MAX_STRING);
                int flags = in.u8();
                String model = (flags & 1) != 0 ? in.str(MAX_STRING) : null;
                Integer tint = (flags & 4) != 0 ? Integer.valueOf(in.i32()) : null;
                Fallback fallback = (flags & 8) != 0 ? new Fallback(font(in, fonts), in.str(MAX_STRING), in.i32()) : null;
                yield new UiOpen.Item(x, y, id, model, (flags & 2) != 0, tint, fallback);
            }
            case 4 -> new UiOpen.Sprite(position(in), position(in), in.str(MAX_STRING), in.str(MAX_STRING));
            default -> throw new ProtocolException("ordem de pintura desconhecida (" + type + ")");
        };
    }

    private static Hotspot hotspot(ByteReader in, int fonts, int boxes) throws ProtocolException {
        int x = position(in);
        int y = position(in);
        int w = extent(in);
        int h = extent(in);
        int kind = in.u8();
        if (kind >= KINDS.length) {
            throw new ProtocolException("tipo de área desconhecido (" + kind + ")");
        }
        String value = in.str(MAX_STRING);
        int group = in.varint();
        if (group > boxes) {
            throw new ProtocolException("área aponta para uma caixa que não existe");
        }
        int lineCount = in.count(MAX_LINES);
        List<Line> tooltip = new ArrayList<>(lineCount);
        for (int i = 0; i < lineCount; i++) {
            Line line = line(in, 0);
            checkFonts(line, fonts);
            tooltip.add(line);
        }
        return new Hotspot(x, y, w, h, KINDS[kind], value, group - 1, List.copyOf(tooltip));
    }

    /** Argumentos de tradução são linhas dentro de linhas; `depth` conta quantas traduções há por fora. */
    private static Line line(ByteReader in, int depth) throws ProtocolException {
        int count = in.count(MAX_RUNS);
        List<Run> runs = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            int flags = in.u8();
            String text = in.str(MAX_STRING);
            Integer color = (flags & 32) != 0 ? Integer.valueOf(in.i32()) : null;
            int font = (flags & 64) != 0 ? in.varint() : -1;
            boolean translate = (flags & 128) != 0;
            List<Line> args = translate ? args(in, depth) : List.of();
            runs.add(new Run(text, translate, color, font, (flags & 1) != 0, (flags & 2) != 0, (flags & 4) != 0, (flags & 8) != 0, (flags & 16) != 0, args));
        }
        return new Line(List.copyOf(runs));
    }

    private static List<Line> args(ByteReader in, int depth) throws ProtocolException {
        int count = in.count(MAX_ARGS);
        if (count == 0) {
            return List.of();
        }
        if (depth >= MAX_DEPTH) {
            throw new ProtocolException("tradução com argumentos aninhados demais");
        }
        List<Line> args = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            args.add(line(in, depth + 1));
        }
        return List.copyOf(args);
    }

    /** O título vem antes da tabela de fontes, então as fontes das linhas são conferidas depois. */
    private static void checkFonts(Line line, int fonts) throws ProtocolException {
        for (Run run : line.runs()) {
            if (run.font() >= fonts) {
                throw new ProtocolException("texto aponta para uma fonte que não existe");
            }
            for (Line arg : run.args()) {
                checkFonts(arg, fonts);
            }
        }
    }

    private static int font(ByteReader in, int fonts) throws ProtocolException {
        int font = in.varint();
        if (font >= fonts) {
            throw new ProtocolException("ordem aponta para uma fonte que não existe");
        }
        return font;
    }

    private static int position(ByteReader in) throws ProtocolException {
        return in.signed(MAX_COORDINATE);
    }

    private static int extent(ByteReader in) throws ProtocolException {
        return in.bounded(MAX_COORDINATE);
    }
}
