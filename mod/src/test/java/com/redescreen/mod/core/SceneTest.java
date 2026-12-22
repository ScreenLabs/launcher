package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class SceneTest {

    private static final Surface WHITE = Surface.of(1, 1, new int[] { 0xFFFFFFFF });

    private static final Surface GREEN = Surface.of(1, 1, new int[] { 0xFF40A030 });

    private static final Surface BROWN = Surface.of(1, 1, new int[] { 0xFF805030 });

    private static Surface paint(MenuLayout layout, int scale) {
        return Scene.paint(layout, scale, WHITE, GREEN, BROWN, BROWN);
    }

    @Test
    void it_is_dark_behind_the_column_and_bright_around_the_figures() {
        for (int[] size : new int[][] { {320, 240}, {426, 240}, {640, 360} }) {
            MenuLayout layout = MenuLayout.compute(size[0], size[1]);
            Surface image = paint(layout, 2);
            assertEquals(size[0] * 2, image.width);
            assertEquals(size[1] * 2, image.height);
            Rect row = layout.rows().get(2);
            assertTrue((image.get(row.x() * 2, row.y() * 2) & 255) < 80, size[0] + " lista");
            assertTrue((image.get((layout.slime().right() + 4) * 2, layout.slime().y() * 2) & 255) > 200, size[0] + " cenário");
        }
    }

    @Test
    void the_ground_has_grass_on_top_and_fades_under_the_footer() {
        MenuLayout layout = MenuLayout.compute(640, 360);
        Surface image = paint(layout, 1);
        int turf = image.get(layout.screen().w() - 4, layout.ground().y() + 3);
        assertTrue((turf >> 8 & 255) > (turf >> 16 & 255), "grama verde");
        assertTrue((image.get(layout.screen().w() - 4, layout.screen().h() - 2) >> 16 & 255) < 60, "rodapé escuro");
        Rect slime = layout.slime();
        int x = slime.x() + slime.w() / 2;
        assertNotEquals(image.get(slime.x() - 40, slime.bottom() - 8), image.get(x, slime.bottom() - 8), "sombra do Péricles");
    }

    @Test
    void a_screen_too_big_for_one_image_is_painted_smaller() {
        assertEquals(3840, paint(MenuLayout.compute(3840, 2160), 4).width, "cai para a maior escala que cabe");
        for (int[] size : new int[][] { {7680, 4320}, {5120, 1440} }) {
            Surface image = paint(MenuLayout.compute(size[0], size[1]), 1);
            assertTrue(image.width <= Surface.MAX_SIDE && image.height <= Surface.MAX_SIDE);
        }
    }

    @Test
    void a_view_of_any_window_fits_the_portal() {
        Surface portal = new Surface(1366, 390);
        for (int height : new int[] { 240, 300, 600 })
            for (int width = 320; width <= 2400; width += 4) {
                Surface view = Scene.view(portal, width, height);
                assertTrue(view.width >= 1 && view.height >= 1, width + "x" + height);
            }
    }
}
