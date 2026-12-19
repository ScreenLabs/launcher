package com.redescreen.mod.core;

import java.util.function.ToIntFunction;

/** Corta um texto que não cabe, terminando em "…". */
public final class Ellipsis {

    private static final String MARK = "…";

    private Ellipsis() {
    }

    /** {@code width} mede um texto na fonte em que ele vai ser desenhado. */
    public static String fit(String text, ToIntFunction<String> width, int max) {
        if (width.applyAsInt(text) <= max) return text;

        int end = text.length();
        while (end > 0) {
            end = text.offsetByCodePoints(end, -1);

            String candidate = text.substring(0, end) + MARK;
            if (width.applyAsInt(candidate) <= max) return candidate;
        }

        return "";
    }
}
