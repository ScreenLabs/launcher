package com.redescreen.mod.core;

import java.text.Normalizer;
import java.util.Locale;

/** Procura um item pelo nome no idioma do jogo ou pelo id, sem ligar para acento e maiúscula. */
public final class Search {

    private Search() {
    }

    /** Todas as palavras de {@code query} aparecem em {@code name} ou no id, em qualquer ordem. */
    public static boolean matches(String query, String name, String id) {
        String text = plain(name + " " + id.substring(id.indexOf(':') + 1));
        for (String word : plain(query).split(" ")) if (!text.contains(word)) return false;

        return true;
    }

    private static String plain(String text) {
        return Normalizer.normalize(text, Normalizer.Form.NFD).replaceAll("\\p{M}", "").toLowerCase(Locale.ROOT).replace('_', ' ').strip();
    }
}
