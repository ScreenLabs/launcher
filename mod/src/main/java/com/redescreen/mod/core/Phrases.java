package com.redescreen.mod.core;

import java.util.List;
import java.util.random.RandomGenerator;

/** O que o Péricles diz quando clicam nele. */
public final class Phrases {

    public static final List<String> ALL = List.of(
            "Boing!",
            "Bora jogar?",
            "Eu sou o mod!",
            "Cuidado, sou grudento.",
            "Hoje tem diamante.",
            "Faço cócegas em creeper.",
            "Só mais uma partida...",
            "Não me divida em dois!",
            "Já arrumou o seu HUD?",
            "Segura C e olha longe.");

    private Phrases() {
    }

    /** Uma frase qualquer, menos a que ele acabou de dizer. */
    public static String next(String previous, RandomGenerator random) {
        int before = previous == null ? -1 : ALL.indexOf(previous);
        if (before < 0) return ALL.get(random.nextInt(ALL.size()));

        return ALL.get((before + 1 + random.nextInt(ALL.size() - 1)) % ALL.size());
    }
}
