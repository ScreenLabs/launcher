package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class PaintTest {

    static int r(int argb) {
        return argb >> 16 & 0xFF;
    }

    static int g(int argb) {
        return argb >> 8 & 0xFF;
    }

    @Test
    void frame_is_light_orange_top_right_and_deep_orange_far_away() {
        int topRight = Paint.FRAME.at(63.5 / 64, 0.5 / 64);
        assertTrue(r(topRight) >= 0xFE && g(topRight) >= 0xBC, Integer.toHexString(topRight));
        assertEquals(0xFFC2410C, Paint.FRAME.at(0.5 / 64, 63.5 / 64));
    }

    @Test
    void hero_shows_its_base_far_from_both_glows() {
        // Canto de baixo à direita: longe do brilho de cima e da sombra de baixo à esquerda.
        assertEquals(0xFFEE6A10, Paint.HERO.at(0.999, 0.999));
        int bottomLeft = Paint.HERO.at(0.5 / 64, 63.5 / 64);
        assertTrue(r(bottomLeft) < 0xC0 && g(bottomLeft) < 0x45, Integer.toHexString(bottomLeft));
    }

    @Test
    void hero_glows_at_the_top_right() {
        int glow = Paint.HERO.at(0.85, 0.0);
        assertTrue(r(glow) >= 0xFE && g(glow) >= 0xB0, Integer.toHexString(glow));
    }
}
