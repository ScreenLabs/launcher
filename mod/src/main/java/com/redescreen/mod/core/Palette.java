package com.redescreen.mod.core;

import java.util.List;

/** As cores prontas do editor do HUD: uma linha de cores vivas e, embaixo de cada uma, a versão clara. */
public final class Palette {

    public record Color(String name, int argb) {
    }

    public static final int COLUMNS = 12;

    public static final List<Color> COLORS = List.of(
            new Color("Branco", 0xFFFFFFFF),
            new Color("Vermelho", 0xFFFF5555),
            new Color("Laranja", Paint.PRIMARY),
            new Color("Dourado", 0xFFFFC53D),
            new Color("Amarelo", 0xFFFFF04D),
            new Color("Limão", 0xFF9BE93B),
            new Color("Verde", 0xFF2FD566),
            new Color("Turquesa", 0xFF35E0D0),
            new Color("Azul-celeste", 0xFF4DBBFF),
            new Color("Azul", 0xFF4D7CFF),
            new Color("Roxo", 0xFFA066FF),
            new Color("Rosa", 0xFFFF5FC8),
            new Color("Cinza", 0xFFC6C6CF),
            new Color("Vermelho claro", 0xFFFF9C9C),
            new Color("Laranja claro", 0xFFFFC98A),
            new Color("Dourado claro", 0xFFFFE29A),
            new Color("Amarelo claro", 0xFFFFF6A8),
            new Color("Limão claro", 0xFFD0F5A9),
            new Color("Verde claro", 0xFFA5F0C0),
            new Color("Turquesa claro", 0xFFB0F5EE),
            new Color("Azul-celeste claro", 0xFFBCE6FF),
            new Color("Azul claro", 0xFFA9BEFF),
            new Color("Roxo claro", 0xFFD3C0FF),
            new Color("Rosa claro", 0xFFFFC4EC));

    private Palette() {
    }
}
