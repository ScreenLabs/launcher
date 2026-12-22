package com.redescreen.mod.core;

import java.util.Locale;
import java.util.regex.Pattern;

/** Cores escritas como {@code #FF9F1A}, sempre opacas. */
public final class Hex {

    private static final Pattern DIGITS = Pattern.compile("[0-9a-fA-F]{3}|[0-9a-fA-F]{6}");

    private Hex() {
    }

    /** A cor escrita, com ou sem {@code #}, em três ou seis dígitos; {@code null} se não é uma cor. */
    public static Integer parse(String text) {
        if (text == null) return null;

        String digits = text.strip();
        if (digits.startsWith("#")) digits = digits.substring(1);
        if (!DIGITS.matcher(digits).matches()) return null;
        if (digits.length() == 3) digits = digits.replaceAll("(.)", "$1$1");

        return opaque(Integer.parseInt(digits, 16));
    }

    public static String text(int color) {
        return String.format(Locale.ROOT, "#%06X", color & 0xFFFFFF);
    }

    public static int opaque(int color) {
        return color | 0xFF000000;
    }

    /** A cor das letras sobre {@code color}: escura no claro, clara no escuro. */
    public static int inkOn(int color) {
        double light = (0.299 * (color >> 16 & 0xFF) + 0.587 * (color >> 8 & 0xFF) + 0.114 * (color & 0xFF)) / 255;

        return light > 0.5 ? Paint.ON_PRIMARY : Paint.INK;
    }
}
