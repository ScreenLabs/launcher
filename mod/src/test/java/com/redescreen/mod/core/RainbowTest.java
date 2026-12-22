package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class RainbowTest {

    @Test
    void a_plain_color_stays_the_same() {
        assertEquals(Paint.PRIMARY, Rainbow.at(Paint.PRIMARY, 1234, 56));
    }

    @Test
    void goes_through_the_colors_and_comes_back() {
        assertEquals(Rainbow.at(Rainbow.RGB, 0, 0), Rainbow.at(Rainbow.RGB, Rainbow.CYCLE_MS, 0));
        assertNotEquals(Rainbow.at(Rainbow.RGB, 0, 0), Rainbow.at(Rainbow.RGB, Rainbow.CYCLE_MS / 2, 0));
        assertNotEquals(Rainbow.at(Rainbow.RGB, 0, 0), Rainbow.at(Rainbow.RGB, 0, 40));
    }

    @Test
    void changes_smoothly_and_never_gets_dark() {
        int before = Rainbow.at(Rainbow.RGB, 0, 0);
        for (int ms = 16; ms <= Rainbow.CYCLE_MS; ms += 16) {
            int now = Rainbow.at(Rainbow.RGB, ms, 0);
            assertEquals(0xFF, now >>> 24);
            for (int shift = 0; shift <= 16; shift += 8) assertTrue(Math.abs((now >> shift & 0xFF) - (before >> shift & 0xFF)) <= 6, "salto em " + ms);
            assertTrue(Math.max(now >> 16 & 0xFF, Math.max(now >> 8 & 0xFF, now & 0xFF)) >= 250, "escuro em " + ms);
            before = now;
        }
    }

    @Test
    void time_that_went_back_is_not_a_problem() {
        assertEquals(Rainbow.at(Rainbow.RGB, Rainbow.CYCLE_MS - 10, 0), Rainbow.at(Rainbow.RGB, -10, 0));
    }
}
