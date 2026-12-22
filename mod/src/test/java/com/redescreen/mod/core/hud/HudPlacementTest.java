package com.redescreen.mod.core.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Settings.Side;
import com.redescreen.mod.core.Settings.Spot;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.junit.jupiter.api.Test;

class HudPlacementTest {

    @Test
    void a_piece_keeps_its_distance_to_the_edge_it_was_dropped_near() {
        Spot corner = HudPlacement.spot(true, 640 - 48 - 4, 360 - 12 - 7, 48, 12, 640, 360);
        assertEquals(new Spot(true, Side.END, 4, Side.END, 7), corner);
        assertEquals(new Rect(960 - 48 - 4, 540 - 12 - 7, 48, 12), HudPlacement.place(corner, 48, 12, 960, 540));
        assertEquals(new Rect(960 - 80 - 4, 540 - 12 - 7, 80, 12), HudPlacement.place(corner, 80, 12, 960, 540), "a peça cresce para dentro");

        Spot middle = HudPlacement.spot(true, 296, 4, 48, 12, 640, 360);
        assertEquals(new Spot(true, Side.MIDDLE, 0, Side.START, 4), middle);
        assertEquals(456, HudPlacement.place(middle, 48, 12, 960, 540).x());
    }

    @Test
    void where_it_is_dropped_is_where_it_comes_back() {
        for (int x : new int[] { 0, 100, 250, 333, 480, 592 })
            for (int y : new int[] { 0, 50, 170, 300, 348 }) {
                Spot spot = HudPlacement.spot(true, x, y, 48, 12, 640, 360);
                assertEquals(new Rect(x, y, 48, 12), HudPlacement.place(spot, 48, 12, 640, 360));
            }
    }

    @Test
    void pieces_stay_whole_on_any_screen() {
        for (int[] screen : new int[][] { {320, 240}, {640, 360}, {1920, 1080} })
            for (Side side : Side.values())
                for (int offset : new int[] { -5000, 0, 5000 })
                    assertTrue(new Rect(0, 0, screen[0], screen[1])
                            .contains(HudPlacement.place(new Spot(true, side, offset, side, offset), 110, 68, screen[0], screen[1])));
        assertEquals(new Rect(0, 0, 500, 300), HudPlacement.place(new Spot(true, Side.END, 0, Side.END, 0), 500, 300, 320, 240));
    }

    @Test
    void dragging_past_the_edge_stops_at_the_edge() {
        assertEquals(new Spot(true, Side.START, 0, Side.END, 0), HudPlacement.spot(true, -30, 900, 48, 12, 640, 360));
    }

    @Test
    void a_piece_sticks_to_margins_centre_and_neighbours() {
        List<Rect> others = List.of(new Rect(100, 80, 60, 12));
        HudPlacement.Snap margin = HudPlacement.snap(new Rect(6, 200, 40, 12), others, 640, 360);
        assertEquals(4, margin.x());
        assertEquals(4, margin.guideX());
        assertEquals(200, margin.y());
        assertNull(margin.guideY());

        assertEquals(300, HudPlacement.snap(new Rect(298, 200, 40, 12), others, 640, 360).x());
        assertEquals(320, HudPlacement.snap(new Rect(298, 200, 40, 12), others, 640, 360).guideX());

        HudPlacement.Snap below = HudPlacement.snap(new Rect(102, 95, 40, 12), others, 640, 360);
        assertEquals(100, below.x(), "alinha com a esquerda da outra");
        assertEquals(93, below.y(), "encosta embaixo da outra");
    }

    @Test
    void the_default_places_do_not_overlap_even_in_the_preview() {
        Map<HudItem, int[]> sizes = Map.of(
                HudItem.FPS, new int[] {48, 12},
                HudItem.PING, new int[] {48, 12},
                HudItem.COORDS, new int[] {110, 12},
                HudItem.ARMOR, new int[] {44, 68},
                HudItem.EFFECTS, new int[] {110, 36},
                HudItem.KEYS, new int[] {58, 58});
        for (int[] screen : new int[][] { {320, 240}, {250, 140}, {640, 360} }) {
            List<Rect> placed = new ArrayList<>();
            sizes.forEach((item, size) -> placed.add(HudPlacement.place(Settings.DEFAULT.items().get(item), size[0], size[1], screen[0], screen[1])));
            for (int i = 0; i < placed.size(); i++)
                for (int j = i + 1; j < placed.size(); j++)
                    assertFalse(placed.get(i).intersects(placed.get(j)), screen[0] + ": " + placed.get(i) + " x " + placed.get(j));
        }
    }

    @Test
    void the_preview_draws_as_big_as_fits_in_whole_window_pixels() {
        assertEquals(2, HudPlacement.previewPixel(194, 97, 3));
        assertEquals(3, HudPlacement.previewPixel(222, 128, 4));
        assertEquals(2, HudPlacement.previewPixel(238, 153, 2));
        assertEquals(1, HudPlacement.previewPixel(100, 60, 3), "nunca menos que um");
    }

    @Test
    void what_is_stacked_on_an_empty_piece_closes_the_gap() {
        Rect fps = new Rect(4, 4, 44, 12);
        Rect ping = new Rect(4, 17, 36, 12);
        Rect coords = new Rect(4, 30, 110, 12);
        Rect keys = new Rect(4, 46, 58, 62);
        Rect far = new Rect(4, 200, 40, 12);
        Rect side = new Rect(200, 30, 40, 12);
        List<Rect> placed = List.of(fps, ping, coords, keys, far, side);

        assertEquals(List.of(fps, ping, new Rect(4, 17, 110, 12), new Rect(4, 33, 58, 62), far, side), HudPlacement.collapse(placed, Set.of(1), 360));
        assertEquals(placed, HudPlacement.collapse(placed, Set.of(), 360));
        assertEquals(new Rect(4, 7, 58, 62), HudPlacement.collapse(placed, Set.of(0, 1, 2), 360).get(3), "três vazias seguidas");
    }

    @Test
    void in_the_lower_half_the_stack_falls_down() {
        List<Rect> placed = List.of(new Rect(300, 250, 44, 20), new Rect(300, 271, 44, 69));
        assertEquals(new Rect(300, 320, 44, 20), HudPlacement.collapse(placed, Set.of(1), 360).get(0));
    }
}
