package com.redescreen.mod.core;

/**
 * Uma imagem em memória (ARGB, alfa reto) com o pouco de desenho que o menu
 * precisa: formas de cantos arredondados com borda suave. É pintada na
 * resolução real da janela, por isso fica lisa em qualquer escala de GUI.
 */
public final class Surface {

    /** Teto de cada lado: uma janela absurda não vira uma imagem absurda. */
    public static final int MAX_SIDE = 4096;

    public final int width;

    public final int height;

    private final int[] argb;

    public Surface(int width, int height) {
        this.width = Math.max(1, Math.min(MAX_SIDE, width));
        this.height = Math.max(1, Math.min(MAX_SIDE, height));
        this.argb = new int[this.width * this.height];
    }

    /** Uma imagem que já existe (um PNG lido), linha a linha, de cima para baixo. */
    public static Surface of(int width, int height, int[] argb) {
        if (width < 1 || height < 1 || width > MAX_SIDE || height > MAX_SIDE || argb.length < width * height)
            throw new IllegalArgumentException("imagem de " + width + "x" + height + " com " + argb.length + " pixels");

        Surface surface = new Surface(width, height);
        System.arraycopy(argb, 0, surface.argb, 0, width * height);

        return surface;
    }

    /**
     * A mesma imagem em outro tamanho, pela média da área que cada pixel novo
     * cobre. A média pesa pela opacidade, então borda transparente não escurece.
     */
    public Surface resized(int newWidth, int newHeight) {
        Surface out = new Surface(newWidth, newHeight);
        if (out.width == width && out.height == height) {
            System.arraycopy(argb, 0, out.argb, 0, argb.length);
            return out;
        }

        double stepX = (double) width / out.width;
        double stepY = (double) height / out.height;

        for (int y = 0; y < out.height; y++) {
            double top = y * stepY;
            double bottom = top + stepY;

            for (int x = 0; x < out.width; x++) {
                double left = x * stepX;
                double right = left + stepX;
                double alpha = 0, red = 0, green = 0, blue = 0, area = 0;

                for (int sy = (int) top; sy < bottom && sy < height; sy++) {
                    double tall = Math.min(bottom, sy + 1) - Math.max(top, sy);

                    for (int sx = (int) left; sx < right && sx < width; sx++) {
                        double weight = tall * (Math.min(right, sx + 1) - Math.max(left, sx));
                        if (weight <= 0) continue;

                        int pixel = argb[sy * width + sx];
                        double opacity = (pixel >>> 24) / 255.0 * weight;

                        area += weight;
                        alpha += opacity;
                        red += (pixel >> 16 & 0xFF) * opacity;
                        green += (pixel >> 8 & 0xFF) * opacity;
                        blue += (pixel & 0xFF) * opacity;
                    }
                }

                if (alpha <= 0 || area <= 0) continue;

                out.argb[y * out.width + x] = (int) Math.round(alpha / area * 255) << 24
                        | (int) Math.round(red / alpha) << 16
                        | (int) Math.round(green / alpha) << 8
                        | (int) Math.round(blue / alpha);
            }
        }

        return out;
    }

    /** A mesma imagem com cada pixel virando um quadrado de {@code times} de lado, sem suavizar. */
    public Surface enlarged(int times) {
        Surface out = new Surface(width * times, height * times);
        for (int y = 0; y < out.height; y++) {
            for (int x = 0; x < out.width; x++) out.argb[y * out.width + x] = argb[y / times * width + x / times];
        }

        return out;
    }

    /** A cor num ponto qualquer, misturando os quatro pixels em volta; fora da imagem vale a borda. */
    public int smooth(double x, double y) {
        double px = Math.max(0, Math.min(width - 1.0, x - 0.5));
        double py = Math.max(0, Math.min(height - 1.0, y - 0.5));
        int left = (int) px;
        int top = (int) py;
        int right = Math.min(width - 1, left + 1);
        int bottom = Math.min(height - 1, top + 1);

        return mix(mix(argb[top * width + left], argb[top * width + right], px - left),
                mix(argb[bottom * width + left], argb[bottom * width + right], px - left), py - top);
    }

    /** De {@code from} ({@code share} 0) até {@code to} ({@code share} 1), canal por canal. */
    public static int mix(int from, int to, double share) {
        int out = 0;
        for (int shift = 24; shift >= 0; shift -= 8) {
            int a = from >>> shift & 0xFF;
            int b = to >>> shift & 0xFF;
            out |= (int) Math.round(a + (b - a) * share) << shift;
        }

        return out;
    }

    /** Um retângulo de cantos retos, por cima do que já está na imagem. */
    public void rect(int x, int y, int w, int h, int color) {
        roundedRect(x, y, w, h, 0, Shader.solid(color));
    }

    /** Troca a cor de cada pixel. */
    public interface Recolor {
        int at(int x, int y, int color);
    }

    public void recolor(Recolor change) {
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) argb[y * width + x] = change.at(x, y, argb[y * width + x]);
        }
    }

    /** Fora da imagem não faz nada. */
    public void set(int x, int y, int color) {
        if (x >= 0 && y >= 0 && x < width && y < height) argb[y * width + x] = color;
    }

    /** Põe outra imagem por cima, com o canto dela em {@code (x, y)}. */
    public void draw(Surface other, int x, int y) {
        for (int row = 0; row < other.height; row++) {
            for (int column = 0; column < other.width; column++) {
                if (x + column >= 0 && y + row >= 0 && x + column < width && y + row < height)
                    blend((y + row) * width + x + column, other.argb[row * other.width + column], 1);
            }
        }
    }

    /** Um pedaço da imagem; o que cair fora dela é transparente. */
    public Surface part(int x, int y, int w, int h) {
        Surface out = new Surface(w, h);
        for (int row = 0; row < out.height; row++) {
            for (int column = 0; column < out.width; column++) out.argb[row * out.width + column] = get(x + column, y + row);
        }

        return out;
    }

    /** Fora da imagem é transparente. */
    public int get(int x, int y) {
        if (x < 0 || y < 0 || x >= width || y >= height) return 0;

        return argb[y * width + x];
    }

    /** Linha a linha, de cima para baixo. */
    public int[] argb() {
        return argb;
    }

    public void fill(Shader shader) {
        for (int y = 0; y < height; y++) {
            double v = (y + 0.5) / height;
            for (int x = 0; x < width; x++) argb[y * width + x] = shader.at((x + 0.5) / width, v);
        }
    }

    /** Pinta por cima do que já está na imagem. */
    public void roundedRect(double x, double y, double w, double h, double radius, Shader shader) {
        if (w <= 0 || h <= 0) return;

        double r = Math.max(0, Math.min(radius, Math.min(w, h) / 2));
        int left = Math.max(0, (int) Math.floor(x));
        int top = Math.max(0, (int) Math.floor(y));
        int right = Math.min(width, (int) Math.ceil(x + w));
        int bottom = Math.min(height, (int) Math.ceil(y + h));

        for (int py = top; py < bottom; py++) {
            double cy = py + 0.5;
            double v = clamp01((cy - y) / h);
            for (int px = left; px < right; px++) {
                double cx = px + 0.5;
                double coverage = coverage(cx, cy, x, y, w, h, r);
                if (coverage <= 0) continue;

                blend(py * width + px, shader.at(clamp01((cx - x) / w), v), coverage);
            }
        }
    }

    /** Quanto do pixel de centro {@code (cx, cy)} fica dentro da forma, de 0 a 1. */
    private static double coverage(double cx, double cy, double x, double y, double w, double h, double radius) {
        if (w <= 0 || h <= 0) return 0;

        double qx = Math.abs(cx - (x + w / 2)) - (w / 2 - radius);
        double qy = Math.abs(cy - (y + h / 2)) - (h / 2 - radius);
        double outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
        double distance = outside + Math.min(Math.max(qx, qy), 0) - radius;

        return clamp01(0.5 - distance);
    }

    private void blend(int index, int source, double coverage) {
        double sa = (source >>> 24) / 255.0 * coverage;
        if (sa <= 0) return;

        int below = argb[index];
        double da = (below >>> 24) / 255.0;
        double outA = sa + da * (1 - sa);
        int out = (int) Math.round(outA * 255) << 24;

        for (int shift = 16; shift >= 0; shift -= 8) {
            double sc = source >> shift & 0xFF;
            double dc = below >> shift & 0xFF;
            double channel = (sc * sa + dc * da * (1 - sa)) / outA;

            out |= (int) Math.round(channel) << shift;
        }

        argb[index] = out;
    }

    private static double clamp01(double value) {
        return Math.max(0, Math.min(1, value));
    }
}
