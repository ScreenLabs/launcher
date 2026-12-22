package com.redescreen.mod.core;

import com.redescreen.mod.core.Settings.Side;
import com.redescreen.mod.core.Settings.Spot;
import java.util.Locale;

/** As peças do HUD: onde cada uma começa e as cores dela. Os efeitos ficam onde o jogo mostra os dele. */
public enum HudItem {
    FPS("FPS", new Spot(true, Side.START, 4, Side.START, 4), "Número", Paint.INK, "Sigla", 0xFFC6C6CF),
    PING("Ping", new Spot(true, Side.START, 4, Side.START, 17), "Número", Paint.GOOD, "Sigla", 0xFFC6C6CF),
    COORDS("Coords", new Spot(true, Side.START, 4, Side.START, 30), "Números", Paint.INK, "Letras", 0xFFFFB84D),
    ARMOR("Armadura", new Spot(true, Side.END, 4, Side.END, 4), "Número", Paint.INK, "Barra", Paint.GOOD),
    EFFECTS("Efeitos", new Spot(false, Side.END, 4, Side.START, 4), "Nome", Paint.INK, "Tempo", 0xFFC6C6CF),
    KEYS("Teclas", new Spot(false, Side.START, 4, Side.START, 46), "Letras", Paint.INK, "Apertada", Paint.PRIMARY);

    private final String label;

    private final Spot start;

    private final String main;

    private final int mainColor;

    private final String detail;

    private final int detailColor;

    HudItem(String label, Spot start, String main, int mainColor, String detail, int detailColor) {
        this.label = label;
        this.start = start;
        this.main = main;
        this.mainColor = mainColor;
        this.detail = detail;
        this.detailColor = detailColor;
    }

    /** O nome no arquivo de configuração. */
    public String id() {
        return name().toLowerCase(Locale.ROOT);
    }

    public String label() {
        return label;
    }

    /** O que essa cor pinta nesta peça. */
    public String label(HudPart part) {
        return part == HudPart.MAIN ? main : detail;
    }

    /** A cor de quem não escolheu nenhuma. */
    public int color(HudPart part) {
        return part == HudPart.MAIN ? mainColor : detailColor;
    }

    /** Se começa ligada e onde. */
    public Spot start() {
        return start;
    }
}
