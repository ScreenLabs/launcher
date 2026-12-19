package com.redescreen.mod.core.ui;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class PackShaderTest {

    @Test
    void pure_white_is_nudged_so_the_pack_shader_does_not_erase_it() {
        assertEquals(0xFFFEFEFE, PackShader.safeFill(0xFFFFFFFF));
        assertEquals(0x80FEFEFE, PackShader.safeFill(0x80FFFFFF));
    }

    @Test
    void every_other_colour_is_left_alone() {
        assertEquals(0xFFFFA500, PackShader.safeFill(0xFFFFA500));
        assertEquals(0xFF000000, PackShader.safeFill(0xFF000000));
        assertEquals(0xFFFFFFFE, PackShader.safeFill(0xFFFFFFFE));
    }

    @Test
    void the_hover_highlight_is_not_pure_white_either() {
        assertEquals(PackShader.HIGHLIGHT, PackShader.safeFill(PackShader.HIGHLIGHT));
    }
}
