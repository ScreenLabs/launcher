package com.redescreen.mod.core;

/** As duas cores de uma peça do HUD: a do que se lê e a do que acompanha. {@link HudItem} diz o nome de cada uma. */
public enum HudPart {
    MAIN("color"),
    DETAIL("detail");

    private final String id;

    HudPart(String id) {
        this.id = id;
    }

    /** O nome no arquivo de configuração. */
    public String id() {
        return id;
    }
}
