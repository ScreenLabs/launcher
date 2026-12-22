package com.redescreen.mod.core.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.redescreen.mod.core.HudItem;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.Settings.Spot;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class HudPlacementTest {

    @Test
    void items_stay_whole_on_any_screen() {
        for (int[] screen : new int[][] { {320, 240}, {640, 360}, {1920, 1080} })
            for (double x : new double[] { 0, 0.5, 1 })
                for (double y : new double[] { 0, 0.5, 1 })
                    assertTrue(new Rect(0, 0, screen[0], screen[1]).contains(HudPlacement.place(new Spot(true, x, y), 110, 68, screen[0], screen[1])));
    }

    @Test
    void an_item_bigger_than_the_screen_starts_at_the_corner() {
        assertEquals(new Rect(0, 0, 500, 300), HudPlacement.place(new Spot(true, 1, 1), 500, 300, 320, 240));
        assertEquals(new Spot(true, 0, 0), HudPlacement.spot(true, 40, 40, 500, 300, 320, 240));
    }

    @Test
    void where_it_is_dropped_is_where_it_comes_back() {
        Spot spot = HudPlacement.spot(true, 100, 50, 48, 12, 640, 360);
        assertEquals(new Rect(100, 50, 48, 12), HudPlacement.place(spot, 48, 12, 640, 360));
    }

    @Test
    void dragging_past_the_edge_stops_at_the_edge() {
        assertEquals(new Spot(true, 0, 1), HudPlacement.spot(true, -30, 900, 48, 12, 640, 360));
    }

    @Test
    void the_default_places_do_not_overlap_on_the_smallest_screen() {
        Map<HudItem, int[]> sizes = Map.of(
                HudItem.FPS, new int[] {48, 12},
                HudItem.PING, new int[] {48, 12},
                HudItem.COORDS, new int[] {110, 12},
                HudItem.ARMOR, new int[] {44, 68},
                HudItem.EFFECTS, new int[] {110, 36},
                HudItem.KEYS, new int[] {58, 58});
        List<Rect> placed = new ArrayList<>();
        sizes.forEach((item, size) -> placed.add(HudPlacement.place(Settings.DEFAULT.items().get(item), size[0], size[1], 320, 240)));
        for (int i = 0; i < placed.size(); i++)
            for (int j = i + 1; j < placed.size(); j++)
                assertFalse(placed.get(i).intersects(placed.get(j)), placed.get(i) + " x " + placed.get(j));
    }
}
