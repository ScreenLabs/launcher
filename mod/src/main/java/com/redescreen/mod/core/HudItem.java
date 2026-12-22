package com.redescreen.mod.core;

import java.util.Locale;

/**
 * As peças do HUD e onde cada uma começa. O lugar é uma fração do espaço
 * livre: 0 encosta na esquerda ou no topo, 1 na direita ou embaixo.
 */
public enum HudItem {
    FPS("FPS", true, 0, 0),
    PING("Ping", true, 0, 0.06),
    COORDS("Coordenadas", true, 0, 0.12),
    ARMOR("Armadura", true, 0, 0.25),
    EFFECTS("Efeitos", false, 0.5, 0.2),
    KEYS("Teclas", false, 1, 0.3);

    private final String label;

    private final boolean onByDefault;

    private final double defaultX;

    private final double defaultY;

    HudItem(String label, boolean onByDefault, double defaultX, double defaultY) {
        this.label = label;
        this.onByDefault = onByDefault;
        this.defaultX = defaultX;
        this.defaultY = defaultY;
    }

    /** O nome no arquivo de configuração. */
    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }

    public String label() {
        return label;
    }

    public boolean onByDefault() {
        return onByDefault;
    }

    public double defaultX() {
        return defaultX;
    }

    public double defaultY() {
        return defaultY;
    }
}
