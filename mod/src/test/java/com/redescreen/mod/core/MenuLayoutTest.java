package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class MenuLayoutTest {

    static final int[][] SIZES = {
        {320, 240}, {426, 240}, {420, 260}, {480, 270}, {640, 360}, {854, 480}, {960, 540}, {1280, 720}, {1920, 1080}, {3840, 2160}
    };

    @Test
    void the_column_the_figures_and_the_footer_fit_and_stay_apart() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            List<Rect> column = new ArrayList<>(List.of(layout.logo(), layout.play()));
            column.addAll(layout.rows());
            column.add(layout.footer());

            for (int i = 0; i < column.size(); i++) {
                assertTrue(layout.screen().contains(column.get(i)), at + " " + column.get(i));
                for (int j = i + 1; j < column.size(); j++)
                    assertFalse(column.get(i).intersects(column.get(j)), at + " " + column.get(i) + " x " + column.get(j));
                assertFalse(layout.slime().intersects(column.get(i)), at + " Péricles x " + column.get(i));
                if (layout.skin() != null) assertFalse(layout.skin().intersects(column.get(i)), at + " jogador x " + column.get(i));
                assertEquals(layout.play().x(), column.get(i).x(), at + " alinhado à esquerda");
            }
            assertTrue(layout.screen().contains(layout.slime()), at);
            assertTrue(layout.skin() == null || layout.screen().contains(layout.skin()), at);
        }
    }

    @Test
    void the_figures_stand_on_the_ground() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            Rect turf = new Rect(0, layout.ground().y(), layout.screen().w(), MenuLayout.TURF * layout.pixel());
            assertEquals(layout.screen().bottom(), layout.ground().bottom());
            // A arte do Péricles tem três pixels vazios embaixo dele.
            int feet = layout.slime().bottom() - 3 * layout.pixel();
            assertTrue(feet > turf.y() && feet <= turf.bottom(), size[0] + "x" + size[1] + " Péricles em " + feet);
            if (layout.skin() != null) assertTrue(turf.contains(10, layout.skin().bottom() - 1), size[0] + "x" + size[1]);
        }
    }

    @Test
    void every_option_is_big_enough_to_click() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            assertEquals(MenuLayout.ROWS, layout.rows().size());
            assertTrue(layout.play().w() >= 140 && layout.play().h() >= 34);
            for (Rect row : layout.rows()) assertTrue(row.w() >= 140 && row.h() >= 18, size[0] + "x" + size[1] + " " + row);
        }
    }

    @Test
    void the_slime_is_drawn_in_whole_pixels_and_has_room_to_speak() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            assertEquals(MenuLayout.SLIME * layout.pixel(), layout.slime().w());
            assertEquals(layout.slime().w(), layout.slime().h());
            assertTrue(layout.bubbleRoom() >= 130, size[0] + "x" + size[1] + " " + layout.bubbleRoom());
        }
    }

    @Test
    void only_a_narrow_window_drops_the_skin() {
        assertNull(MenuLayout.compute(320, 240).skin());
        assertNotNull(MenuLayout.compute(426, 240).skin());
        assertNotNull(MenuLayout.compute(640, 360).skin());
    }

    @Test
    void a_minimised_window_does_not_break_the_math() {
        for (int[] size : new int[][] { {0, 0}, {1, 1}, {100, 50} })
            assertEquals(MenuLayout.compute(320, 240), MenuLayout.compute(size[0], size[1]));
    }
}
