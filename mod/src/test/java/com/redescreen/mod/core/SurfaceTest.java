package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class SurfaceTest {

    @Test
    void rounded_rect_is_solid_inside_empty_outside_and_soft_on_the_curve() {
        Surface surface = new Surface(40, 40);
        surface.roundedRect(4, 4, 32, 32, 8, Shader.solid(0xFFFFFFFF));
        assertEquals(0xFFFFFFFF, surface.get(20, 20));
        assertEquals(0, surface.get(1, 1) >>> 24);
        assertEquals(0, surface.get(4, 4) >>> 24, "o canto do quadrado fica fora da curva");
        int onCurve = surface.get(6, 6) >>> 24;
        assertTrue(onCurve > 0 && onCurve < 255, "alfa " + onCurve);
    }

    @Test
    void painting_over_blends_by_alpha() {
        Surface surface = new Surface(4, 4);
        surface.fill(Shader.solid(0xFF000000));
        surface.roundedRect(0, 0, 4, 4, 0, Shader.solid(0x80FFFFFF));
        int mid = surface.get(2, 2);
        assertEquals(0xFF, mid >>> 24);
        assertTrue((mid & 0xFF) >= 0x7E && (mid & 0xFF) <= 0x82, Integer.toHexString(mid));
    }

    @Test
    void the_shader_sees_the_shape_from_corner_to_corner() {
        Surface surface = new Surface(10, 10);
        surface.roundedRect(2, 2, 6, 6, 0, (u, v) -> u < 0.5 ? 0xFFFF0000 : 0xFF0000FF);
        assertEquals(0xFFFF0000, surface.get(2, 4));
        assertEquals(0xFF0000FF, surface.get(7, 4));
    }

    @Test
    void sizes_are_clamped_and_reads_outside_are_empty() {
        assertEquals(1, new Surface(0, -3).width);
        assertEquals(1, new Surface(0, -3).height);
        assertEquals(Surface.MAX_SIDE, new Surface(100_000, 10).width);
        assertEquals(0, new Surface(4, 4).get(-1, 9));
    }

    @Test
    void a_shape_partly_off_the_surface_is_clipped_not_an_error() {
        Surface surface = new Surface(8, 8);
        surface.roundedRect(-10, -10, 40, 14, 3, Shader.solid(0xFFFFFFFF));
        assertEquals(0xFFFFFFFF, surface.get(4, 1));
        assertEquals(0, surface.get(4, 7) >>> 24);
    }

    @Test
    void shrinking_averages_the_pixels_without_darkening_the_see_through_ones() {
        int[] checker = new int[16];
        for (int y = 0; y < 4; y++) for (int x = 0; x < 4; x++) checker[y * 4 + x] = (x + y) % 2 == 0 ? 0xFFFFFFFF : 0x00000000;
        Surface small = Surface.of(4, 4, checker).resized(2, 2);
        assertEquals(2, small.width);
        assertEquals(2, small.height);
        int pixel = small.get(1, 1);
        assertTrue(Math.abs((pixel >>> 24) - 128) <= 1, "metade do alfa: " + Integer.toHexString(pixel));
        assertEquals(0xFFFFFF, pixel & 0xFFFFFF, "branco continua branco, não vira cinza");
    }

    @Test
    void resizing_to_the_same_size_changes_nothing() {
        int[] pixels = {0xFF112233, 0x80445566, 0x00000000, 0xFFFFFFFF};
        Surface same = Surface.of(2, 2, pixels).resized(2, 2);
        for (int i = 0; i < 4; i++) assertEquals(pixels[i], same.argb()[i]);
    }

    @Test
    void shrinking_by_an_uneven_amount_keeps_a_solid_image_solid() {
        int[] solid = new int[7 * 5];
        java.util.Arrays.fill(solid, 0xFF336699);
        Surface small = Surface.of(7, 5, solid).resized(3, 2);
        for (int pixel : small.argb()) assertEquals(0xFF336699, pixel);
    }

    @Test
    void an_image_given_with_too_few_pixels_is_refused() {
        org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class, () -> Surface.of(4, 4, new int[3]));
    }

    @Test
    void a_part_is_a_cut_of_the_picture() {
        Surface part = Surface.of(3, 1, new int[] { 1, 2, 3 }).part(1, 0, 3, 1);
        assertArrayEquals(new int[] { 2, 3, 0 }, part.argb());
    }

    @Test
    void enlarging_repeats_pixels_and_smooth_reads_between_them() {
        Surface two = Surface.of(2, 1, new int[] { 0xFF000000, 0xFFFFFFFF });
        assertArrayEquals(new int[] { 0xFF000000, 0xFF000000, 0xFFFFFFFF, 0xFFFFFFFF, 0xFF000000, 0xFF000000, 0xFFFFFFFF, 0xFFFFFFFF }, two.enlarged(2).argb());
        assertEquals(0xFF000000, two.smooth(-3, 0));
        assertEquals(0xFF808080, two.smooth(1, 0.5));
        assertEquals(0xFFFFFFFF, two.smooth(9, 9));
    }
}
