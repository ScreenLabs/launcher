package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class ZoomTest {

    @Test
    void at_rest_nothing_changes() {
        Zoom zoom = new Zoom();
        assertEquals(1, zoom.factor(0));
        assertFalse(zoom.scroll(1, 0));
        assertEquals(1, zoom.factor(5000));
    }

    @Test
    void it_eases_in_and_out() {
        Zoom zoom = new Zoom();
        zoom.hold(true, 4, 0);
        assertTrue(zoom.factor(60) > 1 && zoom.factor(60) < 4);
        assertEquals(4, zoom.factor(120), 1e-9);
        zoom.hold(false, 4, 200);
        assertTrue(zoom.factor(260) > 1 && zoom.factor(260) < 4);
        assertEquals(1, zoom.factor(320), 1e-9);
    }

    @Test
    void holding_every_tick_does_not_restart_the_ease() {
        Zoom zoom = new Zoom();
        for (long now = 0; now <= 200; now += 50) zoom.hold(true, 4, now);
        assertEquals(4, zoom.factor(200), 1e-9);
    }

    @Test
    void the_wheel_stays_between_2_and_10_and_is_forgotten_on_release() {
        Zoom zoom = new Zoom();
        zoom.hold(true, 4, 0);
        for (int i = 0; i < 50; i++) assertTrue(zoom.scroll(1, 200));
        assertEquals(10, zoom.factor(5000), 1e-9);
        for (int i = 0; i < 50; i++) zoom.scroll(-1, 5000);
        assertEquals(2, zoom.factor(9000), 1e-9);
        zoom.hold(false, 4, 9000);
        assertFalse(zoom.scroll(1, 9100));
        zoom.hold(true, 4, 10_000);
        assertEquals(4, zoom.factor(11_000), 1e-9);
    }

    @Test
    void letting_go_half_way_in_goes_back_from_where_it_was() {
        Zoom zoom = new Zoom();
        zoom.hold(true, 4, 0);
        double half = zoom.factor(60);
        zoom.hold(false, 4, 60);
        assertEquals(half, zoom.factor(60), 1e-9);
        assertEquals(1, zoom.factor(180), 1e-9);
    }

    @Test
    void the_strength_is_shown_only_for_a_moment_after_the_wheel() {
        Zoom zoom = new Zoom();
        zoom.hold(true, 4, 0);
        assertEquals("", zoom.told(50));
        zoom.scroll(1, 100);
        assertEquals("5x", zoom.told(200));
        zoom.scroll(1, 300);
        assertEquals("6,3x", zoom.told(400));
        assertEquals("", zoom.told(300 + Zoom.TOLD_MS));
        zoom.scroll(1, 5000);
        zoom.hold(false, 4, 5100);
        assertEquals("", zoom.told(5150));
    }
}
