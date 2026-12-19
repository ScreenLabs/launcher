package com.redescreen.mod.core;

/** A cor de cada ponto de uma forma. */
@FunctionalInterface
public interface Shader {

    /** {@code u} e {@code v} vão de 0 a 1 dentro da forma. Devolve ARGB com alfa reto. */
    int at(double u, double v);

    static Shader solid(int argb) {
        return (u, v) -> argb;
    }
}
