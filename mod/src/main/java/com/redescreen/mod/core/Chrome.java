package com.redescreen.mod.core;

import java.util.function.IntBinaryOperator;

/**
 * As peças das telas do Péricles, pintadas como blocos: contorno escuro, luz em
 * cima e sombra embaixo. Um pixel da imagem é um pixel de GUI; o jogo amplia sem
 * suavizar, então as bordas ficam retas em qualquer escala.
 */
public final class Chrome {

    public enum Look {
        /** Ação principal da tela. */
        PLAY,
        /** Botão discreto sobre a folha escura. */
        QUIET,
        /** Linha de uma lista: só aparece com o mouse em cima. */
        ROW,
    }

    /** O material de um bloco. {@code foot} é a altura da sombra embaixo. */
    private record Block(int outline, int light, int fill, int shade, int foot) {
    }

    private static final Block ORANGE = new Block(0xFF3A1B00, 0xFFFFC865, Paint.PRIMARY, 0xFFC96A00, 3);

    private static final Block ORANGE_LIT = new Block(0xFFFFE7B8, 0xFFFFDE94, 0xFFFFB63F, 0xFFDD7F0C, 3);

    /** O trilho de um interruptor ligado: mais escuro que a bolinha, para ela aparecer. */
    private static final Block TRACK = new Block(0xFF3A1B00, 0xFF8F4700, 0xFFC26A08, 0xFFD98016, 1);

    private static final Block TRACK_LIT = new Block(0xFFFFE7B8, 0xFFA85A08, 0xFFDD7F0C, 0xFFF09428, 1);

    private static final Block GRAY = new Block(0xFF08080B, 0xFF4A4A56, 0xFF2D2D36, 0xFF1D1D24, 2);

    private static final Block GRAY_LIT = new Block(Paint.PRIMARY, 0xFF5D5D6B, 0xFF3B3B46, 0xFF292932, 2);

    private static final Block ROW_LIT = new Block(0xE6FF9F1A, 0x40FFFFFF, 0xB8262630, 0xB817171E, 2);

    private static final Block CHIP_ON = new Block(0xFFE08A12, 0xFF5F3E12, 0xFF46300F, 0xFF38260C, 1);

    private static final Block CHIP_ON_LIT = new Block(0xFFFFC865, 0xFF7A5218, 0xFF5C3F14, 0xFF46300F, 1);

    private static final Block CHIP_OFF = new Block(0xFF3E3E49, 0xFF1A1A20, 0xFF1A1A20, 0xFF1A1A20, 0);

    private static final Block CHIP_OFF_LIT = new Block(0xFF8A8A96, 0xFF2A2A32, 0xFF2A2A32, 0xFF2A2A32, 0);

    private static final Block GROOVE = new Block(0xFF08080B, 0xFF101014, 0xFF1C1C22, 0xFF2C2C35, 1);

    private static final Block GROOVE_LIT = new Block(0xFF8A8A96, 0xFF17171C, 0xFF202027, 0xFF2E2E37, 1);

    private static final Block FIELD_LIT = new Block(Paint.PRIMARY, 0xFF101014, 0xFF1C1C22, 0xFF2C2C35, 1);

    private static final Block CARD = new Block(0xFF08080B, 0xFF33333D, 0xFF1E1E25, 0xFF16161B, 2);

    private static final Block SHEET = new Block(0xFF060608, Paint.PRIMARY, 0xFF121217, 0xFF0B0B0F, 3);

    private static final Block BUBBLE = new Block(Paint.PRIMARY, 0xFF17171C, 0xFF17171C, 0xFF17171C, 0);

    private static final Block SLICE = new Block(0xF208080B, 0xF24A4A56, 0xE626262E, 0xF217171C, 3);

    /** O meio da roda: escurece o mundo atrás do Péricles, que some na frente de ouro ou areia. */
    private static final int HOLE = 0x8C0B0B10;

    private static final int LABEL_PADDING = 6;

    /** Largura do − e do + nas pontas da régua. */
    public static final int SLIDER_END = 13;

    private static final int KNOB = 7;

    /** Quanto a fatia escolhida da roda cresce para fora. */
    private static final int GROWN = 3;

    private Chrome() {
    }

    /** Quanto da largura de um botão o texto pode ocupar. A margem encolhe nos botões de uma letra só. */
    public static int labelRoom(int width) {
        return width - 2 * Math.min(LABEL_PADDING, width / 8);
    }

    public static Surface button(int w, int h, Look look, boolean lit) {
        return switch (look) {
            case PLAY -> plate(w, h, lit ? ORANGE_LIT : ORANGE);
            case QUIET -> plate(w, h, lit ? GRAY_LIT : GRAY);
            case ROW -> lit ? plate(w, h, ROW_LIT) : new Surface(w, h);
        };
    }

    /** Um interruptor com o Péricles de bolinha: acordado à direita quando ligado, dormindo à esquerda quando não. */
    public static Surface toggle(int w, int h, boolean on, boolean lit) {
        Block track = on ? lit ? TRACK_LIT : TRACK : lit ? GROOVE_LIT : GROOVE;
        Surface surface = plate(w, h, track);
        Icon knob = on ? Icon.SLIME : Icon.SLIME_OFF;
        surface.draw(knob.surface(1), on ? w - 1 - knob.width() : 1, (h - knob.height()) / 2);

        return surface;
    }

    /** Um botãozinho de liga e desliga. A marca de ligado vai junto do nome, que é de quem desenha o texto. */
    public static Surface chip(int w, int h, boolean on, boolean lit) {
        return plate(w, h, on ? lit ? CHIP_ON_LIT : CHIP_ON : lit ? CHIP_OFF_LIT : CHIP_OFF);
    }

    public static Surface card(int w, int h) {
        return plate(w, h, CARD);
    }

    /** A folha de uma tela: um filete laranja em cima e o brilho dele descendo pela esquerda. */
    public static Surface sheet(int w, int h) {
        Surface surface = plate(w, h, SHEET);
        surface.recolor((x, y, color) -> {
            if (color != SHEET.fill) return color;
            double glow = Math.max(0, 1 - Math.hypot(x / 190.0, y / 90.0));

            return Surface.mix(color, 0xFF6B3A10, glow * 0.6);
        });

        return surface;
    }

    /** Um balão de fala com a ponta embaixo, a {@code tail} pixels da esquerda. As quatro linhas de baixo são da ponta. */
    public static Surface bubble(int w, int h, int tail) {
        int body = h - 4;
        int at = Math.clamp(tail, 4, Math.max(4, w - 10));

        return relief(w, h, BUBBLE, (x, y) -> y < body ? inside(x, y, w, body) : x >= at && x < at + 6 - (y - body) ? 0 : -1);
    }

    /** O sulco escuro de um exemplo ou de uma miniatura. */
    public static Surface groove(int w, int h) {
        return plate(w, h, GROOVE);
    }

    /** Uma caixa de texto; {@code lit} é quando se escreve nela. */
    public static Surface field(int w, int h, boolean lit) {
        return plate(w, h, lit ? FIELD_LIT : GROOVE);
    }

    /** A régua do zoom: − e + nas pontas e, entre eles, o trilho cheio até o botão. */
    public static Surface slider(int w, int h, double share, boolean lit) {
        Surface surface = new Surface(w, h);
        Block end = lit ? GRAY_LIT : GRAY;
        surface.draw(plate(SLIDER_END - 1, h, end), 0, 0);
        surface.draw(plate(SLIDER_END - 1, h, end), w - SLIDER_END + 1, 0);
        surface.rect(3, h / 2 - 1, SLIDER_END - 7, 1, Paint.INK);
        surface.rect(w - SLIDER_END + 4, h / 2 - 1, SLIDER_END - 7, 1, Paint.INK);
        surface.rect(w - SLIDER_END + 6, h / 2 - 3, 1, 5, Paint.INK);

        int from = SLIDER_END + 1;
        int middle = knob(w, share);
        int top = h / 2 - 2;
        surface.draw(plate(w - from * 2, 5, GROOVE), from, top);
        if (middle > from + 1) surface.rect(from + 1, top + 1, middle - from - 1, 3, 0xFFC96A00);
        surface.draw(plate(KNOB, h, lit ? ORANGE_LIT : ORANGE), middle - KNOB / 2, 0);
        surface.rect(middle, h / 2, 1, 1, Paint.PRIMARY);

        return surface;
    }

    /** O pixel do meio do botão de uma régua de largura {@code w}. */
    public static int knob(int w, double share) {
        int first = SLIDER_END + 1 + KNOB / 2;

        return first + (int) Math.round((w - 1 - first * 2) * Math.clamp(share, 0.0, 1.0));
    }

    /** O contrário de {@link #knob}: quanto da régua fica à esquerda de {@code x}. */
    public static double share(int w, double x) {
        int first = SLIDER_END + 1 + KNOB / 2;

        return Math.clamp((x - first) / (w - 1 - first * 2), 0.0, 1.0);
    }

    /** A roda de atalhos com a fatia {@code picked} acesa, ou nenhuma com {@code -1}. */
    public static Surface wheel(int count, int picked) {
        double middle = Wheel.SIZE / 2.0 - 0.5;
        Surface surface = relief(Wheel.SIZE, Wheel.SIZE, SLICE, (x, y) -> {
            int slice = Wheel.slice(x - middle, y - middle, count, 0);

            return slice == picked ? -1 : slice;
        });
        if (picked >= 0) surface.draw(relief(Wheel.SIZE, Wheel.SIZE, ORANGE,
                (x, y) -> Wheel.slice(x - middle, y - middle, count, GROWN) == picked ? picked : -1), 0, 0);
        surface.recolor((x, y, color) -> Math.hypot(x - middle, y - middle) < Wheel.INNER - 1 ? HOLE : color);

        return surface;
    }

    private static Surface plate(int w, int h, Block block) {
        return relief(w, h, block, (x, y) -> inside(x, y, w, h));
    }

    /** O retângulo sem os três pixels de cada canto. */
    private static int inside(int x, int y, int w, int h) {
        int fromSide = Math.min(x, w - 1 - x);
        int fromEdge = Math.min(y, h - 1 - y);

        return fromSide < 0 || fromEdge < 0 || fromSide + fromEdge < 2 && w > 8 && h > 6 || fromSide + fromEdge < 1 ? -1 : 0;
    }

    /** Dá volume a cada região: {@code shape} diz de qual região é um pixel, ou {@code -1} fora de todas. */
    private static Surface relief(int w, int h, Block block, IntBinaryOperator shape) {
        int[] region = new int[(w + 2) * (h + 2)];
        java.util.Arrays.fill(region, -1);
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) region[(y + 1) * (w + 2) + x + 1] = shape.applyAsInt(x, y);

        Surface surface = new Surface(w, h);
        for (int y = 0; y < h; y++) {
            for (int x = 0; x < w; x++) {
                int at = (y + 1) * (w + 2) + x + 1;
                if (region[at] >= 0) surface.set(x, y, tone(region, at, w + 2, block));
            }
        }

        return surface;
    }

    private static int tone(int[] region, int at, int stride, Block block) {
        if (edge(region, at, stride)) return block.outline;
        if (edge(region, at - stride, stride) && region[at - stride * 2] != region[at]) return block.light;
        for (int below = 1; below <= block.foot; below++) if (region[at + stride * (below + 1)] != region[at]) return block.shade;

        return block.fill;
    }

    private static boolean edge(int[] region, int at, int stride) {
        int own = region[at];

        return region[at - 1] != own || region[at + 1] != own || region[at - stride] != own || region[at + stride] != own;
    }
}
