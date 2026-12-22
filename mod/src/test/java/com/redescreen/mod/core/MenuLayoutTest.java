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
    void everything_stays_inside_the_sheet_and_nothing_overlaps() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            assertTrue(layout.screen().contains(layout.sheet()), at);

            List<Rect> blocks = new ArrayList<>(List.of(layout.logo(), layout.hero(), layout.footer()));
            blocks.addAll(layout.buttons());
            if (layout.skin() != null) blocks.add(layout.skin());
            for (Rect block : blocks) {
                assertTrue(layout.sheet().contains(block), at + " " + block);
                assertTrue(block.w() > 0 && block.h() > 0, at + " " + block);
            }
            for (int i = 0; i < blocks.size(); i++)
                for (int j = i + 1; j < blocks.size(); j++)
                    assertFalse(blocks.get(i).intersects(blocks.get(j)), at + " " + blocks.get(i) + " x " + blocks.get(j));

            for (Rect inner : List.of(layout.title(), layout.stats(), layout.play()))
                assertTrue(layout.hero().contains(inner), at + " " + inner);
            assertFalse(layout.title().intersects(layout.stats()), at);
            assertFalse(layout.stats().intersects(layout.play()), at);
            assertEquals(layout.logo().x(), layout.title().x(), at);
            assertEquals(layout.play().x(), layout.stats().x(), at);
            assertEquals(layout.play().w(), layout.stats().w(), at);
            assertEquals(5, layout.play().y() - layout.stats().bottom(), at);

            for (Rect extra : List.of(layout.panel(), layout.slime())) assertTrue(layout.hero().contains(extra), at + " " + extra);
            assertFalse(layout.panel().intersects(layout.play()), at);
            for (Rect other : List.of(layout.title(), layout.stats(), layout.play(), layout.panel()))
                assertFalse(layout.slime().intersects(other), at + " " + layout.slime() + " x " + other);
            assertTrue(layout.panel().w() >= 60, at);
        }
    }

    @Test
    void small_windows_drop_the_skin_and_stack_the_buttons() {
        MenuLayout small = MenuLayout.compute(320, 240);
        assertTrue(small.compact());
        assertNull(small.skin());
        assertEquals(small.buttons().get(0).y(), small.buttons().get(1).y());
        assertTrue(small.buttons().get(2).y() > small.buttons().get(0).y());
    }

    @Test
    void normal_windows_show_the_skin_and_one_row_of_buttons() {
        MenuLayout normal = MenuLayout.compute(640, 360);
        assertFalse(normal.compact());
        assertNotNull(normal.skin());
        assertEquals(1, normal.buttons().stream().map(Rect::y).distinct().count());
    }

    @Test
    void there_are_always_four_buttons_big_enough_to_click() {
        for (int[] size : SIZES) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            assertEquals(4, layout.buttons().size());
            for (Rect button : layout.buttons())
                assertTrue(button.w() >= 60 && button.h() >= 16, size[0] + "x" + size[1] + " " + button);
            Rect singleplayer = layout.buttons().get(0);
            assertEquals(singleplayer.x(), layout.play().x());
            assertEquals(singleplayer.right(), layout.play().right());
            assertTrue(layout.play().w() >= 110 && layout.play().h() >= 18);
        }
    }

    @Test
    void a_minimised_window_does_not_break_the_math() {
        for (int[] size : new int[][] { {0, 0}, {1, 1}, {100, 50} })
            assertEquals(MenuLayout.compute(320, 240), MenuLayout.compute(size[0], size[1]));
    }

    @Test
    void the_content_does_not_stretch_without_limit_on_a_huge_screen() {
        MenuLayout huge = MenuLayout.compute(3840, 2160);
        assertTrue(huge.hero().w() <= 520, "cartão " + huge.hero());
        assertTrue(huge.buttons().get(0).h() <= 24, "botão " + huge.buttons().get(0));
    }
}
