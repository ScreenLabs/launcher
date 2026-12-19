package com.redescreen.mod.core.ui;

import static org.junit.jupiter.api.Assertions.assertEquals;

import com.redescreen.mod.core.proto.UiOpen.Hotspot;
import com.redescreen.mod.core.proto.UiOpen.Kind;
import java.util.List;
import org.junit.jupiter.api.Test;

class ScreenFitTest {

    private static Hotspot area(int x, int y, int w, int h) {
        return new Hotspot(x, y, w, h, Kind.CALLBACK, "", -1, List.of());
    }

    @Test
    void a_screen_smaller_than_the_window_sits_in_the_middle_below_the_title() {
        assertEquals(new ScreenFit(140, 101, 84, 0), ScreenFit.of(480, 270, 200, 84, true));
    }

    @Test
    void without_a_title_the_whole_height_is_used() {
        assertEquals(new ScreenFit(140, 93, 84, 0), ScreenFit.of(480, 270, 200, 84, false));
    }

    @Test
    void a_screen_taller_than_the_window_starts_at_the_top_and_scrolls() {
        assertEquals(new ScreenFit(140, 24, 238, 362), ScreenFit.of(480, 270, 200, 600, true));
    }

    @Test
    void a_screen_wider_than_the_window_starts_at_the_left_edge() {
        assertEquals(0, ScreenFit.of(320, 240, 399, 50, false).left());
    }

    @Test
    void an_empty_or_tiny_window_never_gives_a_negative_view() {
        ScreenFit fit = ScreenFit.of(320, 20, 200, 84, true);
        assertEquals(0, fit.viewHeight());
        assertEquals(84, fit.maxScroll());
    }

    @Test
    void scroll_stays_between_the_top_and_the_end() {
        ScreenFit fit = ScreenFit.of(480, 270, 200, 600, true);
        assertEquals(0, fit.clamp(-5));
        assertEquals(100, fit.clamp(100));
        assertEquals(362, fit.clamp(1000));
        assertEquals(0, ScreenFit.of(480, 270, 200, 84, true).clamp(40));
    }

    @Test
    void the_first_area_under_the_point_wins() {
        List<Hotspot> areas = List.of(area(10, 10, 20, 20), area(0, 0, 100, 100));
        assertEquals(0, ScreenFit.hit(areas, 15, 15));
        assertEquals(1, ScreenFit.hit(areas, 50, 50));
        assertEquals(1, ScreenFit.hit(areas, 30, 30), "a borda direita e a de baixo ficam de fora");
        assertEquals(-1, ScreenFit.hit(areas, 100, 50));
        assertEquals(-1, ScreenFit.hit(areas, -1, 5));
    }

    @Test
    void after_scrolling_the_click_lands_on_the_area_that_is_under_the_mouse() {
        ScreenFit fit = ScreenFit.of(480, 270, 200, 600, true);
        List<Hotspot> areas = List.of(area(0, 0, 200, 16), area(0, 150, 200, 16), area(0, 500, 200, 16));

        assertEquals(0, fit.hit(areas, 150, 30, 0));
        assertEquals(1, fit.hit(areas, 150, 24 + 55, 100));
        assertEquals(-1, fit.hit(areas, 150, 30, 100));
        assertEquals(2, fit.hit(areas, 150, 24 + 140, 362));
    }

    @Test
    void outside_the_visible_part_nothing_is_hit() {
        ScreenFit fit = ScreenFit.of(480, 270, 200, 600, true);
        List<Hotspot> areas = List.of(area(0, 0, 200, 600));

        assertEquals(-1, fit.hit(areas, 150, 23, 0), "acima da tela, onde fica o título");
        assertEquals(0, fit.hit(areas, 150, 24, 0));
        assertEquals(0, fit.hit(areas, 150, 261, 0));
        assertEquals(-1, fit.hit(areas, 150, 262, 0), "abaixo da parte visível");
        assertEquals(-1, fit.hit(areas, 139, 100, 0));
    }
}
