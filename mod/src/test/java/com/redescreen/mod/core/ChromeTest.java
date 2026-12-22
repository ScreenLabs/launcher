package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import org.junit.jupiter.api.Test;

class ChromeTest {

    @Test
    void a_plate_is_a_block_with_cut_corners_a_light_top_and_a_dark_foot() {
        Surface play = Chrome.button(60, 20, Chrome.Look.PLAY, false);
        assertEquals(60, play.width);
        assertEquals(20, play.height);
        for (int[] corner : new int[][] { {0, 0}, {59, 0}, {0, 19}, {59, 19} }) assertEquals(0, play.get(corner[0], corner[1]));
        assertEquals(Paint.PRIMARY, play.get(30, 9));
        assertTrue(light(play.get(30, 1)) > light(play.get(30, 9)));
        assertTrue(light(play.get(30, 18)) < light(play.get(30, 9)));
        assertTrue(light(play.get(30, 0)) < light(play.get(30, 18)));
    }

    @Test
    void every_control_changes_under_the_mouse() {
        for (Chrome.Look look : Chrome.Look.values())
            assertDiffers(Chrome.button(60, 20, look, false), Chrome.button(60, 20, look, true));
        for (boolean on : new boolean[] { false, true }) {
            assertDiffers(Chrome.toggle(28, 14, on, false), Chrome.toggle(28, 14, on, true));
            assertDiffers(Chrome.chip(60, 15, on, false), Chrome.chip(60, 15, on, true));
        }
        assertDiffers(Chrome.slider(100, 12, 0.5, false), Chrome.slider(100, 12, 0.5, true));
    }

    @Test
    void a_list_row_is_invisible_until_the_mouse_is_on_it() {
        assertTrue(Arrays.stream(Chrome.button(60, 20, Chrome.Look.ROW, false).argb()).allMatch(pixel -> pixel >>> 24 == 0));
    }

    @Test
    void a_switch_carries_the_slime_to_the_side_it_is_on() {
        Surface on = Chrome.toggle(28, 14, true, false);
        Surface off = Chrome.toggle(28, 14, false, false);
        assertArrayEquals(Icon.SLIME.surface(1).argb(), opaque(on.part(15, 1, 12, 12), Icon.SLIME));
        assertArrayEquals(Icon.SLIME_OFF.surface(1).argb(), opaque(off.part(1, 1, 12, 12), Icon.SLIME_OFF));
    }

    @Test
    void the_slider_fills_up_to_its_knob() {
        for (double share : new double[] { 0, 0.5, 1 }) {
            Surface slider = Chrome.slider(100, 12, share, false);
            int knob = Chrome.knob(100, share);
            assertTrue(knob >= Chrome.SLIDER_END && knob <= 99 - Chrome.SLIDER_END, "" + knob);
            assertEquals(Paint.PRIMARY, slider.get(knob, 6));
        }
        assertTrue(Chrome.knob(100, 0) < Chrome.knob(100, 0.5) && Chrome.knob(100, 0.5) < Chrome.knob(100, 1));
    }

    @Test
    void where_the_slider_is_clicked_is_where_the_knob_goes() {
        for (int i = 0; i <= 8; i++) assertEquals(i / 8.0, Chrome.share(140, Chrome.knob(140, i / 8.0)), 0.02);
        assertEquals(0, Chrome.share(140, -30));
        assertEquals(1, Chrome.share(140, 900));
    }

    @Test
    void the_wheel_lights_only_the_picked_slice() {
        int middle = Wheel.SIZE / 2;
        for (int count = 1; count <= 8; count++) {
            Surface none = Chrome.wheel(count, -1);
            assertEquals(Wheel.SIZE, none.width);
            int hole = none.get(middle, middle) >>> 24;
            assertTrue(hole > 100 && hole < 180, "o meio só escurece o que está atrás do Péricles");
            for (int picked = 0; picked < count; picked++) {
                Surface wheel = Chrome.wheel(count, picked);
                for (int i = 0; i < count; i++) {
                    int[] at = Wheel.spot(i, count, Wheel.ICONS);
                    assertEquals(i == picked, wheel.get(middle + at[0], middle + at[1]) == Paint.PRIMARY, count + ": " + picked + "/" + i);
                }
            }
        }
    }

    @Test
    void a_small_button_still_has_room_for_one_letter() {
        assertTrue(Chrome.labelRoom(16) >= 10, "16 -> " + Chrome.labelRoom(16));
        assertEquals(88, Chrome.labelRoom(100));
    }

    private static int light(int argb) {
        return (argb >> 16 & 255) + (argb >> 8 & 255) + (argb & 255);
    }

    private static void assertDiffers(Surface a, Surface b) {
        assertFalse(Arrays.equals(a.argb(), b.argb()));
        assertNotEquals(0, a.width);
    }

    /** Só os pixels que o ícone pinta: nos vazios dele aparece o que está atrás. */
    private static int[] opaque(Surface surface, Icon icon) {
        int[] drawn = icon.surface(1).argb();
        int[] out = surface.argb().clone();
        for (int i = 0; i < out.length; i++) if (drawn[i] == 0) out[i] = 0;

        return out;
    }
}
