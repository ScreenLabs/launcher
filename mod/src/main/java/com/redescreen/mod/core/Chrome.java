package com.redescreen.mod.core;

/** As peças fixas do menu, pintadas na resolução da janela: o fundo inteiro e os botões. */
public final class Chrome {

    public enum Look {
        /** O botão branco do cartão laranja. */
        PLAY,
        /** Botão discreto sobre a folha escura. */
        QUIET,
        /** A pílula do status. */
        PILL,
    }

    static final int SHEET_RADIUS = 12;

    static final int CARD_RADIUS = 10;

    static final int BUTTON_RADIUS = 7;

    private static final int PLAY_HOVER = 0xFFFFE9C7;

    private static final int QUIET_HOVER = 0x24FFFFFF;

    private Chrome() {
    }

    /** A maior escala, até a pedida, em que a imagem ainda cabe em {@link Surface#MAX_SIDE}. */
    public static int fittingScale(int width, int height, int scale) {
        int fitting = Math.max(1, scale);
        while (fitting > 1 && (width * fitting > Surface.MAX_SIDE || height * fitting > Surface.MAX_SIDE)) fitting--;

        return fitting;
    }

    /**
     * Moldura laranja, folha escura, cartão laranja e cartão da skin. Sem texto
     * nem botões. Uma tela que nem na escala 1 cabe em {@link Surface#MAX_SIDE}
     * é pintada menor, com tudo na mesma proporção: quem desenha estica a
     * imagem sobre a tela inteira e cada peça continua no lugar.
     */
    public static Surface background(MenuLayout layout, int scale) {
        Rect screen = layout.screen();
        double s = fittingScale(screen.w(), screen.h(), scale);
        int longest = Math.max(screen.w(), screen.h());
        if (longest * s > Surface.MAX_SIDE) s = (double) Surface.MAX_SIDE / longest;

        Surface surface = new Surface((int) Math.round(screen.w() * s), (int) Math.round(screen.h() * s));

        surface.fill(Paint.FRAME);
        rounded(surface, layout.sheet(), s, SHEET_RADIUS, Shader.solid(Paint.BG));
        rounded(surface, layout.hero(), s, CARD_RADIUS, Paint.HERO);

        Rect skin = layout.skin();
        if (skin != null) {
            rounded(surface, skin, s, CARD_RADIUS, Shader.solid(Paint.SURFACE));
            surface.outline(skin.x() * s, skin.y() * s, skin.w() * s, skin.h() * s, CARD_RADIUS * s, 1, Paint.HAIRLINE);
        }

        return surface;
    }

    /** Um botão de {@code w} por {@code h} pixels de GUI, transparente fora dos cantos. */
    public static Surface button(int w, int h, int scale, Look look, boolean hover) {
        int s = fittingScale(w, h, scale);
        int width = w * s;
        int height = h * s;
        Surface surface = new Surface(width, height);
        double radius = look == Look.PILL ? height / 2.0 : BUTTON_RADIUS * s;

        switch (look) {
            case PLAY -> surface.roundedRect(0, 0, width, height, radius, Shader.solid(hover ? PLAY_HOVER : 0xFFFFFFFF));
            case QUIET -> {
                surface.roundedRect(0, 0, width, height, radius, Shader.solid(hover ? QUIET_HOVER : Paint.FILL_2));
                surface.outline(0, 0, width, height, radius, 1, hover ? Paint.HAIRLINE_2 : Paint.HAIRLINE);
            }
            case PILL -> {
                surface.roundedRect(0, 0, width, height, radius, Shader.solid(Paint.FILL_1));
                surface.outline(0, 0, width, height, radius, 1, Paint.HAIRLINE);
            }
        }

        return surface;
    }

    /** O ponto do status: um círculo de {@code size} pixels de GUI. */
    public static Surface dot(int size, int scale, int argb) {
        int side = size * fittingScale(size, size, scale);
        Surface surface = new Surface(side, side);
        surface.roundedRect(0, 0, side, side, side / 2.0, Shader.solid(argb));

        return surface;
    }

    private static void rounded(Surface surface, Rect rect, double scale, int radius, Shader shader) {
        surface.roundedRect(rect.x() * scale, rect.y() * scale, rect.w() * scale, rect.h() * scale, radius * scale, shader);
    }
}
