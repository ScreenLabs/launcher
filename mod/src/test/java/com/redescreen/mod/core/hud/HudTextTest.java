package com.redescreen.mod.core.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class HudTextTest {

    @Test
    void time_left_reads_like_a_clock() {
        assertEquals("1:23", HudText.duration(83 * 20));
        assertEquals("0:05", HudText.duration(100));
        assertEquals("1:00:00", HudText.duration(72_000));
        assertEquals("∞", HudText.duration(-1));
    }

    @Test
    void coordinates_are_the_block_the_player_is_in() {
        assertEquals("-1 64 12", HudText.coords(-0.5, 64.9, 12.2));
    }

    @Test
    void durability_is_never_zero_while_the_item_exists() {
        assertEquals("100%", HudText.durability(0, 363));
        assertEquals("1%", HudText.durability(362, 363));
        assertEquals("", HudText.durability(0, 0));
    }

    @Test
    void levels_are_roman_up_to_ten() {
        assertEquals("", HudText.level(0));
        assertEquals("II", HudText.level(1));
        assertEquals("X", HudText.level(9));
        assertEquals("256", HudText.level(255));
    }
}
