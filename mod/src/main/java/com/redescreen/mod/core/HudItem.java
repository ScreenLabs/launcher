package com.redescreen.mod.core;

import com.redescreen.mod.core.Settings.Side;
import com.redescreen.mod.core.Settings.Spot;
import java.util.Locale;

/** As peças do HUD e onde cada uma começa. Os efeitos ficam onde o jogo mostra os dele. */
public enum HudItem {
    FPS("FPS", new Spot(true, Side.START, 4, Side.START, 4)),
    PING("Ping", new Spot(true, Side.START, 4, Side.START, 17)),
    COORDS("Coords", new Spot(true, Side.START, 4, Side.START, 30)),
    ARMOR("Armadura", new Spot(true, Side.END, 4, Side.END, 4)),
    EFFECTS("Efeitos", new Spot(false, Side.END, 4, Side.START, 4)),
    KEYS("Teclas", new Spot(false, Side.START, 4, Side.START, 46));

    private final String label;

    private final Spot start;

    HudItem(String label, Spot start) {
        this.label = label;
        this.start = start;
    }

    /** O nome no arquivo de configuração. */
    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }

    public String label() {
        return label;
    }

    /** Se começa ligada e onde. */
    public Spot start() {
        return start;
    }
}
