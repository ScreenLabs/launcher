package com.redescreen.mod.core.ui;

/**
 * Cuidados com os shaders que o pack do Screen troca no cliente. Eles foram escritos para a
 * dialog do jogo, mas valem para qualquer coisa pintada com o pack ligado.
 */
public final class PackShader {

    /** Destaque da área sob o mouse: branco bem transparente, um tom abaixo do branco puro. */
    public static final int HIGHLIGHT = 0x22FEFEFE;

    private PackShader() {}

    /**
     * O shader {@code dialog_outline} apaga retângulos de branco puro em certas colunas (é como
     * ele some com a moldura da dialog). Um tom abaixo é igual para o olho e passa.
     */
    public static int safeFill(int color) {
        return (color & 0x00FFFFFF) == 0x00FFFFFF ? color & 0xFFFEFEFE : color;
    }
}
