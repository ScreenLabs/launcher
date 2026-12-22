package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.redescreen.mod.core.Hold.Result;
import org.junit.jupiter.api.Test;

class HoldTest {

    private final Hold hold = new Hold();

    @Test
    void a_quick_press_is_a_tap() {
        assertEquals(Result.NONE, hold.update(true, true, 1000));
        assertEquals(Result.NONE, hold.update(false, true, 1100));
        assertEquals(Result.TAP, hold.update(false, false, 1150));
        assertEquals(Result.NONE, hold.update(false, false, 1200));
    }

    @Test
    void a_long_press_is_held_and_happens_once() {
        hold.update(true, true, 1000);
        assertEquals(Result.HELD, hold.update(false, true, 1000 + Hold.LONG_MS));
        assertEquals(Result.NONE, hold.update(false, true, 1500));
        assertEquals(Result.NONE, hold.update(false, false, 1600));
    }

    @Test
    void a_press_that_starts_and_ends_between_two_reads_is_a_tap() {
        assertEquals(Result.TAP, hold.update(true, false, 1000));
        assertEquals(Result.NONE, hold.update(false, false, 1050));
    }

    @Test
    void a_forgotten_press_does_nothing() {
        hold.update(true, true, 1000);
        hold.forget();
        assertEquals(Result.NONE, hold.update(false, true, 2000));
        assertEquals(Result.NONE, hold.update(false, false, 2050));
    }
}
