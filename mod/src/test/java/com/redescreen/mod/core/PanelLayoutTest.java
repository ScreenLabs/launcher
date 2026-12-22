package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class PanelLayoutTest {

    @Test
    void everything_fits_the_sheet_and_nothing_overlaps() {
        for (int[] size : MenuLayoutTest.SIZES) {
            PanelLayout layout = PanelLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            Rect screen = new Rect(0, 0, size[0], size[1]);
            assertTrue(screen.contains(layout.sheet()), at + " " + layout.sheet());
            assertTrue(screen.contains(layout.slime()), at + " " + layout.slime());

            List<Rect> blocks = new ArrayList<>(List.of(layout.title(), layout.keys(), layout.arrange(), layout.done()));
            if (layout.preview() != null) blocks.remove(layout.arrange());
            blocks.addAll(layout.cards());
            for (Rect block : blocks) assertTrue(layout.sheet().contains(block), at + " " + block);
            assertApart(blocks, at);
            assertFalse(layout.slime().intersects(layout.title()), at);
            for (Rect card : layout.cards()) assertFalse(layout.slime().intersects(card), at);
        }
    }

    @Test
    void the_controls_of_each_card_stay_in_it_and_apart() {
        for (int[] size : MenuLayoutTest.SIZES) {
            PanelLayout layout = PanelLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            List<List<Rect>> controls = new ArrayList<>();
            for (int i = 0; i < 4; i++) controls.add(new ArrayList<>(List.of(layout.names().get(i), layout.hints().get(i), layout.toggles().get(i))));
            controls.get(0).addAll(layout.chips());
            if (layout.preview() != null) {
                controls.get(0).add(layout.preview());
                assertTrue(layout.preview().contains(layout.arrange()), at);
                controls.get(2).add(layout.sample());
                controls.get(3).add(layout.shortcuts());
            }
            controls.get(1).addAll(List.of(layout.slider(), layout.factor()));
            controls.get(2).add(layout.sound());
            controls.get(3).add(layout.edit());

            for (int i = 0; i < 4; i++) {
                for (Rect control : controls.get(i)) assertTrue(layout.cards().get(i).contains(control), at + " " + i + " " + control);
                assertApart(controls.get(i), at + " cartão " + i);
            }
        }
    }

    @Test
    void the_targets_are_big_enough() {
        for (int[] size : MenuLayoutTest.SIZES) {
            PanelLayout layout = PanelLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            assertEquals(HudItem.values().length, layout.chips().size());
            for (Rect chip : layout.chips()) assertTrue(chip.w() >= 58 && chip.h() >= 14, at + " " + chip);
            for (Rect button : List.of(layout.keys(), layout.arrange(), layout.done())) assertTrue(button.w() >= 60 && button.h() >= 16, at + " " + button);
            for (Rect name : layout.names()) assertTrue(name.w() >= 100, at + " " + name);
            assertTrue(layout.slider().w() >= 60, at);
        }
    }

    @Test
    void a_roomy_window_shows_the_preview_and_a_small_one_a_list() {
        assertNull(PanelLayout.compute(320, 240).preview());
        for (int[] size : new int[][] { {426, 240}, {480, 270}, {640, 360} }) {
            Rect preview = PanelLayout.compute(size[0], size[1]).preview();
            assertNotNull(preview);
            assertTrue(preview.w() >= 170 && preview.h() >= 90, size[0] + "x" + size[1] + " " + preview);
        }
    }

    private static void assertApart(List<Rect> blocks, String at) {
        for (int i = 0; i < blocks.size(); i++)
            for (int j = i + 1; j < blocks.size(); j++)
                assertFalse(blocks.get(i).intersects(blocks.get(j)), at + " " + blocks.get(i) + " x " + blocks.get(j));
    }
}
