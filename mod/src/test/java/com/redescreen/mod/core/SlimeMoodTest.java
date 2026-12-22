package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.redescreen.mod.core.SlimeMood.Face;
import java.util.stream.LongStream;
import org.junit.jupiter.api.Test;

class SlimeMoodTest {

    private static SlimeMood.Pose still(SlimeMood mood, long now) {
        return mood.pose(now, 0, 0, false);
    }

    @Test
    void it_blinks_now_and_then() {
        SlimeMood mood = new SlimeMood(0);
        long closed = LongStream.range(0, 12_000).filter(t -> still(mood, t).face() == Face.BLINK).count();
        assertTrue(closed >= 200 && closed <= 900, "" + closed);
    }

    @Test
    void its_eyes_follow_the_mouse() {
        SlimeMood mood = new SlimeMood(0);
        assertEquals(Face.LEFT, mood.pose(10, -200, 30, false).face());
        assertEquals(Face.RIGHT, mood.pose(10, 200, -30, false).face());
        assertEquals(Face.UP, mood.pose(10, 20, -150, false).face());
        assertEquals(Face.DOWN, mood.pose(10, 20, 150, false).face());
        assertEquals(Face.OPEN, mood.pose(10, 5, 5, false).face());
    }

    @Test
    void a_poke_is_a_happy_hop_that_ends_on_the_ground() {
        SlimeMood mood = new SlimeMood(0);
        mood.poke(1000);
        assertEquals(0, still(mood, 1000).lift());
        assertTrue(still(mood, 1200).lift() >= 6);
        assertEquals(Face.HAPPY, still(mood, 1200).face());
        assertEquals(0, still(mood, 1400).lift());
        assertEquals(Face.OPEN, still(mood, 3000).face());
    }

    @Test
    void it_cheers_for_as_long_as_asked() {
        SlimeMood mood = new SlimeMood(0);
        assertTrue(LongStream.range(5000, 6000).anyMatch(t -> mood.pose(t, 0, 0, true).lift() > 2));
        assertEquals(Face.HAPPY, mood.pose(5000, -200, 0, true).face());
    }

    @Test
    void left_alone_it_falls_asleep_and_any_movement_wakes_it() {
        SlimeMood mood = new SlimeMood(0);
        assertFalse(still(mood, 30_000).asleep());
        SlimeMood.Pose asleep = still(mood, 61_000);
        assertTrue(asleep.asleep());
        assertEquals(Face.BLINK, asleep.face());
        assertFalse(mood.pose(61_100, 40, 0, false).asleep());
    }

    @Test
    void it_breathes_one_pixel_at_a_time() {
        SlimeMood mood = new SlimeMood(0);
        assertEquals(2, LongStream.range(0, 4000).map(t -> still(mood, t).squash()).distinct().count());
        assertTrue(LongStream.range(0, 4000).allMatch(t -> still(mood, t).squash() <= 1));
    }
}
