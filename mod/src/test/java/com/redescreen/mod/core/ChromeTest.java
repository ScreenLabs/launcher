package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class ChromeTest {

    private static final Surface PORTAL = Surface.of(1, 1, new int[] { 0xFFFFFFFF });

    @Test
    void scenery_is_brightest_in_the_middle_and_shaded_under_controls() {
        for (int width : new int[] { 320, 640 }) {
            MenuLayout layout = MenuLayout.compute(width, 360);
            Surface image = Chrome.background(layout, 2, PORTAL);
            assertEquals(width * 2, image.width);
            assertEquals(720, image.height);
            int center = image.get(width, 360) & 255;
            assertTrue(center > 220);
            assertTrue((image.get(20, 360) & 255) < 90);
            assertTrue((image.get(width, 700) & 255) < 90);
        }
    }

    @Test
    void a_huge_window_does_not_ask_for_a_huge_image() {
        Surface background = Chrome.background(MenuLayout.compute(3840, 2160), 4, PORTAL);
        assertTrue(background.width <= Surface.MAX_SIDE && background.height <= Surface.MAX_SIDE);
        assertEquals(3840, background.width, "cai para a maior escala que cabe");
    }

    @Test
    void buttons_are_transparent_outside_their_corners_and_change_on_hover() {
        Surface play = Chrome.button(120, 22, 2, Chrome.Look.PLAY, false);
        assertEquals(240, play.width);
        assertEquals(0, play.get(0, 0) >>> 24);
        assertEquals(Paint.PRIMARY, play.get(120, 22));
        assertNotEquals(play.get(120, 22), Chrome.button(120, 22, 2, Chrome.Look.PLAY, true).get(120, 22));
    }

    @Test
    void quiet_buttons_and_pills_shade_the_scenery() {
        for (Chrome.Look look : new Chrome.Look[] { Chrome.Look.QUIET, Chrome.Look.PILL }) {
            int middle = Chrome.button(100, 20, 2, look, false).get(100, 20);
            assertTrue(middle >>> 24 > 0xC0 && middle >>> 24 < 255, look + " " + Integer.toHexString(middle));
        }
    }

    @Test
    void the_status_dot_is_a_filled_circle() {
        Surface dot = Chrome.dot(5, 2, Paint.GOOD);
        assertEquals(10, dot.width);
        assertEquals(10, dot.height);
        assertEquals(Paint.GOOD, dot.get(5, 5));
        assertEquals(0, dot.get(0, 0) >>> 24, "o canto fica fora do círculo");
    }

    @Test
    void a_screen_too_big_for_one_image_is_painted_smaller_with_everything_in_place() {
        for (int[] size : new int[][] { { 7680, 4320 }, { 5120, 1440 } }) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            Surface background = Chrome.background(layout, 1, PORTAL);
            assertTrue(background.width <= Surface.MAX_SIDE && background.height <= Surface.MAX_SIDE);

            assertTrue((background.get(background.width / 2, background.height / 2) & 255) > 220);
        }
    }
}
