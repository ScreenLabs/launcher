package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.stream.LongStream;
import org.junit.jupiter.api.Test;

class SlimeMoodTest {

    @Test
    void it_blinks_now_and_then() {
        SlimeMood mood = new SlimeMood(0);
        long closed = LongStream.range(0, 12_000).filter(t -> mood.pose(t, false).blink()).count();
        assertTrue(closed >= 200 && closed <= 900, "" + closed);
    }

    @Test
    void a_poke_is_a_hop_that_ends_on_the_ground() {
        SlimeMood mood = new SlimeMood(0);
        mood.poke(1000);
        assertEquals(0, mood.pose(1000, false).lift(), 1e-9);
        assertTrue(mood.pose(1200, false).lift() > 0.2);
        assertEquals(0, mood.pose(1400, false).lift(), 1e-9);
        assertEquals(0, mood.pose(9000, false).lift(), 1e-9);
    }

    @Test
    void the_mouse_squashes_it_a_little() {
        assertEquals(0.94, new SlimeMood(0).pose(10, true).squash(), 1e-9);
        assertEquals(1, new SlimeMood(0).pose(10, false).squash(), 1e-9);
    }
}
