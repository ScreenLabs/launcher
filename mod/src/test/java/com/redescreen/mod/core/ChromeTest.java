package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class ChromeTest {

    @Test
    void background_has_the_frame_at_the_edge_and_the_sheet_inside() {
        MenuLayout layout = MenuLayout.compute(640, 360);
        Surface background = Chrome.background(layout, 2);
        assertEquals(1280, background.width);
        assertEquals(720, background.height);
        assertEquals(0xFFC2410C, background.get(2, 717), "moldura no canto de baixo à esquerda");
        Rect footer = layout.footer();
        assertEquals(Paint.BG, background.get((footer.x() + footer.w() / 2) * 2, (footer.y() + footer.h() / 2) * 2));
        Rect play = layout.play();
        int inHero = background.get((play.x() + play.w() / 2) * 2, (play.y() - 2) * 2);
        assertTrue((inHero >> 16 & 0xFF) > 0xB0, "laranja do cartão: " + Integer.toHexString(inHero));
    }

    @Test
    void the_compact_background_has_no_skin_card() {
        MenuLayout layout = MenuLayout.compute(320, 240);
        Surface background = Chrome.background(layout, 1);
        assertEquals(320, background.width);
        Rect hero = layout.hero();
        assertEquals(Paint.BG, background.get(hero.right() + 2, hero.y() - 3), "só a folha fora do cartão");
    }

    @Test
    void a_huge_window_does_not_ask_for_a_huge_image() {
        Surface background = Chrome.background(MenuLayout.compute(3840, 2160), 4);
        assertTrue(background.width <= Surface.MAX_SIDE && background.height <= Surface.MAX_SIDE);
        assertEquals(3840, background.width, "cai para a maior escala que cabe");
    }

    @Test
    void buttons_are_transparent_outside_their_corners_and_change_on_hover() {
        Surface play = Chrome.button(120, 22, 2, Chrome.Look.PLAY, false);
        assertEquals(240, play.width);
        assertEquals(0, play.get(0, 0) >>> 24);
        assertEquals(0xFFFFFFFF, play.get(120, 22));
        assertNotEquals(play.get(120, 22), Chrome.button(120, 22, 2, Chrome.Look.PLAY, true).get(120, 22));
    }

    @Test
    void quiet_buttons_and_pills_are_see_through() {
        for (Chrome.Look look : new Chrome.Look[] { Chrome.Look.QUIET, Chrome.Look.PILL }) {
            int middle = Chrome.button(100, 20, 2, look, false).get(100, 20);
            assertTrue(middle >>> 24 > 0 && middle >>> 24 < 0x40, look + " " + Integer.toHexString(middle));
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
            Surface background = Chrome.background(layout, 1);
            assertTrue(background.width <= Surface.MAX_SIDE && background.height <= Surface.MAX_SIDE);

            Rect hero = layout.hero();
            int x = (int) ((hero.x() + hero.w() / 2.0) * background.width / size[0]);
            int y = (int) ((hero.y() + hero.h() / 2.0) * background.height / size[1]);
            int inHero = background.get(x, y);
            assertTrue((inHero >> 16 & 0xFF) > 0xB0, size[0] + "x" + size[1] + ": o cartão laranja fica onde o texto dele vai: " + Integer.toHexString(inHero));
        }
    }
}
