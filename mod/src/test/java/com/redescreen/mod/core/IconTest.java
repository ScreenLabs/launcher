package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import org.junit.jupiter.api.Test;

class IconTest {

    @Test
    void every_drawing_is_a_full_grid_with_known_colours() {
        for (Icon icon : Icon.values()) {
            Surface drawn = icon.surface(1);
            assertEquals(icon.width() * icon.height(), drawn.argb().length, icon.name());
            assertTrue(Arrays.stream(drawn.argb()).filter(pixel -> pixel != 0).count() > 8, icon.name());
        }
    }

    @Test
    void a_bigger_pixel_only_repeats_the_same_drawing() {
        Surface big = Icon.SWORD.surface(3);
        assertEquals(36, big.width);
        for (int i = 0; i < 9; i++) assertEquals(Icon.SWORD.surface(1).get(8, 1), big.get(24 + i % 3, 3 + i / 3));
    }
}
