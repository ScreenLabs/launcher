package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class WheelTest {

    @Test
    void the_first_slot_is_up_and_they_go_clockwise() {
        assertEquals(0, Wheel.pick(0, -50, 4));
        assertEquals(1, Wheel.pick(50, 0, 4));
        assertEquals(2, Wheel.pick(0, 50, 4));
        assertEquals(3, Wheel.pick(-50, 0, 4));
    }

    @Test
    void the_middle_picks_nothing() {
        assertEquals(-1, Wheel.pick(5, 5, 4));
        assertEquals(-1, Wheel.pick(0, -50, 0));
    }

    @Test
    void every_slot_is_picked_where_it_is_drawn() {
        for (int count = 1; count <= 8; count++) {
            for (int i = 0; i < count; i++) {
                int[] at = Wheel.spot(i, count, 64);
                assertEquals(i, Wheel.pick(at[0], at[1], count), count + "/" + i);
            }
        }
    }

    @Test
    void a_full_wheel_fits_the_smallest_screen_without_overlap() {
        Rect screen = new Rect(0, 0, 320, 240);
        for (int count = 1; count <= 8; count++) {
            for (int i = 0; i < count; i++) {
                Rect slot = Wheel.slot(i, count, 160, 120);
                assertTrue(screen.contains(slot), count + "/" + i + " " + slot);
                for (int j = 0; j < i; j++) assertFalse(slot.intersects(Wheel.slot(j, count, 160, 120)), count + ": " + i + " x " + j);
            }
        }
    }
}
