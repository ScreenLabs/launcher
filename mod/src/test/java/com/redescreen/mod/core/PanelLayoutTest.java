package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class PanelLayoutTest {

    @Test
    void everything_fits_the_card_and_nothing_overlaps() {
        for (int[] size : MenuLayoutTest.SIZES) {
            PanelLayout layout = PanelLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            assertTrue(new Rect(0, 0, size[0], size[1]).contains(layout.card()), at + " " + layout.card());
            assertEquals(4, layout.rows().size());
            assertEquals(HudItem.values().length, layout.chips().size());

            List<Rect> blocks = new ArrayList<>(List.of(layout.title(), layout.keys(), layout.arrange(), layout.done()));
            blocks.addAll(layout.rows());
            blocks.addAll(layout.chips());
            for (Rect block : blocks) assertTrue(layout.card().contains(block), at + " " + block);
            assertApart(blocks, at);

            List<Rect> targets = new ArrayList<>(List.of(layout.keys(), layout.arrange(), layout.done(), layout.sound()));
            targets.addAll(layout.chips());
            for (Rect target : targets) assertTrue(target.w() >= 40 && target.h() >= 14, at + " " + target);
        }
    }

    @Test
    void the_controls_stay_in_their_row_and_leave_room_for_the_name() {
        for (int[] size : MenuLayoutTest.SIZES) {
            PanelLayout layout = PanelLayout.compute(size[0], size[1]);
            for (int i = 0; i < 4; i++) assertTrue(layout.rows().get(i).contains(layout.toggle(i)));

            List<Rect> zoom = List.of(layout.toggle(1), layout.less(), layout.factor(), layout.more());
            for (Rect control : zoom) assertTrue(layout.rows().get(1).contains(control));
            assertApart(zoom, "zoom");
            assertTrue(layout.rows().get(2).contains(layout.sound()));
            assertFalse(layout.sound().intersects(layout.toggle(2)));
            assertTrue(layout.less().x() - layout.rows().get(1).x() >= 140);
        }
    }

    private static void assertApart(List<Rect> blocks, String at) {
        for (int i = 0; i < blocks.size(); i++)
            for (int j = i + 1; j < blocks.size(); j++)
                assertFalse(blocks.get(i).intersects(blocks.get(j)), at + " " + blocks.get(i) + " x " + blocks.get(j));
    }
}
