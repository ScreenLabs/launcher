package com.redescreen.mod.core;

/**
 * As cores e os dois gradientes do painel da Screen (ARGB). Os gradientes são
 * os do CSS do painel, com os mesmos números de {@code crates/app/src/theme.rs}.
 */
public final class Paint {

    public static final int BG = 0xFF0C0C0E;
    public static final int SURFACE = 0xFF151518;
    public static final int SURFACE_2 = 0xFF202024;
    public static final int INK = 0xFFF0F0F2;
    public static final int ON_INK = 0xFF111113;
    public static final int MUTED = 0xFF9C9CA6;
    public static final int PRIMARY = 0xFFFF9F1A;
    public static final int GOOD = 0xFF4ADE80;
    public static final int BAD = 0xFFF87171;
    public static final int HAIRLINE = 0x14FFFFFF;
    public static final int HAIRLINE_2 = 0x29FFFFFF;
    public static final int FILL_1 = 0x08FFFFFF;
    public static final int FILL_2 = 0x12FFFFFF;

    /** {@code .screen-frame}: laranja claro no canto de cima à direita, escuro longe dele. */
    public static final Shader FRAME = gradient(0xC2410C, new Radial(1.0, 0.0, 0.9, 1.2,
            new double[] { 0.0, 0.45, 1.0 },
            new int[] { 0xFFFFC067, 0xFFF97316, 0xFFC2410C }));

    /** {@code .hero-orange}: um brilho em cima à direita e uma sombra embaixo à esquerda sobre o laranja. */
    public static final Shader HERO = gradient(0xEE6A10,
            new Radial(0.85, 0.0, 1.2, 0.9, new double[] { 0.0, 0.6 }, new int[] { 0xFFFFB648, 0x00FFB648 }),
            new Radial(0.0, 1.0, 0.9, 0.8, new double[] { 0.0, 0.7 }, new int[] { 0xFFB93C04, 0x00B93C04 }));

    private Paint() {
    }

    /** Um gradiente radial elíptico: a cor depende só da distância ao centro, medida em raios. */
    private record Radial(double centerU, double centerV, double radiusU, double radiusV, double[] stops, int[] colors) {

        /** Devolve {a, r, g, b} de 0 a 255, sem arredondar. */
        double[] at(double u, double v) {
            double distance = Math.hypot((u - centerU) / radiusU, (v - centerV) / radiusV);
            int after = stops.length - 1;
            for (int i = 0; i < stops.length; i++) {
                if (distance <= stops[i]) {
                    after = i;
                    break;
                }
            }
            after = Math.max(after, 1);

            double mix = Math.max(0, Math.min(1, (distance - stops[after - 1]) / (stops[after] - stops[after - 1])));
            int from = colors[after - 1];
            int to = colors[after];
            double[] out = new double[4];
            for (int channel = 0; channel < 4; channel++) {
                int shift = 24 - channel * 8;
                double a = from >> shift & 0xFF;
                double b = to >> shift & 0xFF;
                out[channel] = a + (b - a) * mix;
            }

            return out;
        }
    }

    /** As camadas por cima da base opaca, a primeira embaixo. */
    private static Shader gradient(int baseRgb, Radial... layers) {
        return (u, v) -> {
            double r = baseRgb >> 16 & 0xFF;
            double g = baseRgb >> 8 & 0xFF;
            double b = baseRgb & 0xFF;

            for (Radial layer : layers) {
                double[] over = layer.at(u, v);
                double alpha = over[0] / 255.0;
                r += (over[1] - r) * alpha;
                g += (over[2] - g) * alpha;
                b += (over[3] - b) * alpha;
            }

            return 0xFF000000 | (int) Math.round(r) << 16 | (int) Math.round(g) << 8 | (int) Math.round(b);
        };
    }
}
