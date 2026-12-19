package com.redescreen.mod.core;

/** As peças fixas do menu, pintadas na resolução da janela: o fundo inteiro e os botões. */
public final class Chrome {

    public enum Look {
        /** Ação principal do menu. */
        PLAY,
        /** Botão discreto sobre a folha escura. */
        QUIET,
        /** A pílula do status. */
        PILL,
    }

    static final int BUTTON_RADIUS = 5;

    private static final int PLAY_HOVER = 0xFFFFC661;

    private static final int QUIET_HOVER = 0xEA393A43;

    private Chrome() {
    }

    /** A maior escala, até a pedida, em que a imagem ainda cabe em {@link Surface#MAX_SIDE}. */
    public static int fittingScale(int width, int height, int scale) {
        int fitting = Math.max(1, scale);
        while (fitting > 1 && (width * fitting > Surface.MAX_SIDE || height * fitting > Surface.MAX_SIDE)) fitting--;

        return fitting;
    }

    /** Cenário em tela cheia com corte central e sombras sob os controles. */
    public static Surface background(MenuLayout layout, int scale, Surface portal) {
        Rect screen = layout.screen();
        double s = fittingScale(screen.w(), screen.h(), scale);
        int longest = Math.max(screen.w(), screen.h());
        if (longest * s > Surface.MAX_SIDE) s = (double) Surface.MAX_SIDE / longest;

        Surface surface = new Surface((int) Math.round(screen.w() * s), (int) Math.round(screen.h() * s));

        double ratio = Math.max((double) surface.width / portal.width, (double) surface.height / portal.height);
        double cropW = surface.width / ratio;
        double cropH = surface.height / ratio;
        surface.fill((u, v) -> {
            int x = (int) (portal.width * 0.5 + (u - 0.5) * cropW);
            int y = (int) (portal.height * 0.5 + (v - 0.5) * cropH);
            int pixel = portal.get(x, y);
            double sides = Math.min(1, Math.abs(u - 0.52) * 2.6);
            double edge = Math.max(Math.max(0, (0.26 - v) * 3.5), Math.max(0, (v - 0.53) * 2.6));
            double light = 0.94 - 0.76 * Math.min(1, Math.max(sides, edge));
            return 0xFF000000 | ((int) ((pixel >> 16 & 255) * light) + 8) << 16
                    | ((int) ((pixel >> 8 & 255) * light) + 9) << 8 | ((int) ((pixel & 255) * light) + 14);
        });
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
            case PLAY -> surface.roundedRect(0, 0, width, height, radius, Shader.solid(hover ? PLAY_HOVER : Paint.PRIMARY));
            case QUIET -> {
                surface.roundedRect(0, 0, width, height, radius, Shader.solid(hover ? QUIET_HOVER : 0xDD14151C));
                surface.outline(0, 0, width, height, radius, 1, hover ? Paint.HAIRLINE_2 : Paint.HAIRLINE);
            }
            case PILL -> {
                surface.roundedRect(0, 0, width, height, radius, Shader.solid(0xDC101117));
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
}
