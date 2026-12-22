package com.redescreen.mod.core;

/**
 * O fundo do menu, na resolução da janela: o portal do Screen em pé num chão de
 * blocos, escuro atrás da coluna e do rodapé, com a sombra de quem está no chão.
 */
public final class Scene {

    /** Lado de uma textura de bloco, em pixels dela. */
    private static final int BLOCK = 16;

    /** A cor da grama das planícies, que o jogo multiplica pela textura cinza. */
    private static final int GRASS = 0xFF91BD59;

    private static final int NIGHT = 0xFF0B0B10;

    /** Onde fica o S do portal: na imagem e na tela. */
    private static final double SIGN_IN_ART = 0.512;

    private static final double SIGN_ON_SCREEN = 0.58;

    private Scene() {
    }

    /** Um pedaço do portal na proporção pedida, com o S no meio e um pouco mais escuro para o que vai por cima. */
    public static Surface view(Surface portal, int w, int h) {
        Surface view = new Surface(w, h);
        double step = Math.min((double) portal.height / view.height, (double) portal.width / view.width);
        double left = Math.clamp(portal.width * SIGN_IN_ART - view.width * step / 2, 0, Math.max(0, portal.width - view.width * step));
        view.fill((u, v) -> Surface.mix(portal.smooth(left + u * view.width * step, v * view.height * step), NIGHT, 0.15));

        return view;
    }

    /** A maior escala, até a pedida, em que a imagem ainda cabe em {@link Surface#MAX_SIDE}. */
    public static int fittingScale(int width, int height, int scale) {
        int fitting = Math.max(1, scale);
        while (fitting > 1 && (width * fitting > Surface.MAX_SIDE || height * fitting > Surface.MAX_SIDE)) fitting--;

        return fitting;
    }

    public static Surface paint(MenuLayout layout, int scale, Surface portal, Surface grassTop, Surface grassSide, Surface dirt) {
        Rect screen = layout.screen();
        double s = Math.min(fittingScale(screen.w(), screen.h(), scale), (double) Surface.MAX_SIDE / Math.max(screen.w(), screen.h()));
        Surface surface = new Surface((int) Math.round(screen.w() * s), (int) Math.round(screen.h() * s));

        int horizon = layout.ground().y();
        double fit = Math.max((double) horizon / portal.height, Math.max(
                SIGN_ON_SCREEN * screen.w() / (SIGN_IN_ART * portal.width),
                (1 - SIGN_ON_SCREEN) * screen.w() / ((1 - SIGN_IN_ART) * portal.width)));
        double left = SIGN_ON_SCREEN * screen.w() - SIGN_IN_ART * portal.width * fit;
        double top = horizon - portal.height * fit;

        surface.fill((u, v) -> {
            double x = u * screen.w();
            double y = v * screen.h();
            int color = y < horizon
                    ? portal.smooth((x - left) / fit, (y - top) / fit)
                    : ground(layout, x, y - horizon, grassTop, grassSide, dirt);
            color = Surface.mix(color, 0xFF000000, shadow(layout, x, y));

            return 0xFF000000 | Surface.mix(color, NIGHT, night(layout, x, y));
        });

        return surface;
    }

    private static int ground(MenuLayout layout, double x, double depth, Surface grassTop, Surface grassSide, Surface dirt) {
        int column = (int) (x / layout.pixel());
        int row = (int) (depth / layout.pixel());
        // O topo dos blocos, visto quase de lado: as 16 linhas da textura achatadas.
        if (row < MenuLayout.TURF) return times(texel(grassTop, column, row * BLOCK / MenuLayout.TURF), GRASS);

        int down = row - MenuLayout.TURF;

        return down < BLOCK ? texel(grassSide, column, down) : texel(dirt, column, down);
    }

    private static int texel(Surface texture, int x, int y) {
        return texture.get(Math.floorMod(x, BLOCK) * texture.width / BLOCK, Math.floorMod(y, BLOCK) * texture.width / BLOCK);
    }

    private static int times(int a, int b) {
        int out = 0xFF000000;
        for (int shift = 16; shift >= 0; shift -= 8) out |= (a >> shift & 255) * (b >> shift & 255) / 255 << shift;

        return out;
    }

    /** A sombra de contato embaixo de cada um, em degraus do tamanho do pixel da arte. */
    private static double shadow(MenuLayout layout, double x, double y) {
        if (y < layout.ground().y()) return 0;

        Rect slime = layout.slime();
        double shade = under(layout, x, y, slime.x() + slime.w() * 0.5, slime.bottom() - 4.0 * layout.pixel(), slime.w() * 0.52);
        Rect skin = layout.skin();
        if (skin != null) shade = Math.max(shade, under(layout, x, y, skin.x() + skin.w() * 0.5, skin.bottom() - layout.pixel(), skin.w() * 0.42));

        return shade;
    }

    private static double under(MenuLayout layout, double x, double y, double middleX, double middleY, double radius) {
        int pixel = layout.pixel();
        double dx = (Math.floor(x / pixel) + 0.5) * pixel - middleX;
        double dy = (Math.floor(y / pixel) + 0.5) * pixel - middleY;
        double distance = Math.hypot(dx / radius, dy / (3.2 * pixel));

        return distance < 0.75 ? 0.55 : distance < 1 ? 0.3 : 0;
    }

    /** Quanto escurecer: atrás da coluna e, no chão, na direção do rodapé. */
    private static double night(MenuLayout layout, double x, double y) {
        double column = layout.play().right() + 6.0;
        double side = 0.93 * (1 - smooth(column * 0.5, column + (layout.skin() == null ? 26 : 70), x));
        double foot = 0.96 * smooth(layout.ground().y() + (MenuLayout.TURF + 2) * layout.pixel(), layout.footer().y() + 2, y);
        double sky = 0.25 * (1 - smooth(0, layout.screen().h() * 0.3, y));

        return 1 - (1 - side) * (1 - foot) * (1 - sky);
    }

    private static double smooth(double from, double to, double at) {
        double share = Math.clamp((at - from) / (to - from), 0.0, 1.0);

        return share * share * (3 - 2 * share);
    }
}
