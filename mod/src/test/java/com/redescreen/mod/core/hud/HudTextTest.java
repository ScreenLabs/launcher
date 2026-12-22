package com.redescreen.mod.core.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.redescreen.mod.core.Paint;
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
        assertEquals("-1", HudText.block(-0.5));
        assertEquals("64", HudText.block(64.9));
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

    @Test
    void colours_warn_before_it_is_too_late() {
        assertEquals(Paint.GOOD, HudText.latencyColor(35));
        assertEquals(Paint.WARN, HudText.latencyColor(140));
        assertEquals(Paint.BAD, HudText.latencyColor(400));
        assertEquals(Paint.GOOD, HudText.wearColor(0.8));
        assertEquals(Paint.WARN, HudText.wearColor(0.4));
        assertEquals(Paint.BAD, HudText.wearColor(0.1));
    }
}
