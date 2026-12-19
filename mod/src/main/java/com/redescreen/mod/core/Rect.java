package com.redescreen.mod.core;

/** Uma caixa em pixels de GUI. */
public record Rect(int x, int y, int w, int h) {

    public int right() {
        return x + w;
    }

    public int bottom() {
        return y + h;
    }

    public boolean contains(Rect other) {
        return other.x >= x && other.y >= y && other.right() <= right() && other.bottom() <= bottom();
    }

    /** Encostar na borda não conta. */
    public boolean intersects(Rect other) {
        return other.x < right() && other.right() > x && other.y < bottom() && other.bottom() > y;
    }

    public Rect inset(int by) {
        return new Rect(x + by, y + by, w - by * 2, h - by * 2);
    }

    public boolean contains(double px, double py) {
        return px >= x && px < right() && py >= y && py < bottom();
    }
}
