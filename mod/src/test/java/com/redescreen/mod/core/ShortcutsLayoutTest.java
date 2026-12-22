package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;

class ShortcutsLayoutTest {

    @Test
    void everything_fits_the_sheet_and_nothing_overlaps() {
        for (int[] size : MenuLayoutTest.SIZES) {
            ShortcutsLayout layout = ShortcutsLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            assertTrue(new Rect(0, 0, size[0], size[1]).contains(layout.sheet()), at + " " + layout.sheet());
            assertTrue(layout.slime().y() >= 0, at);

            List<Rect> blocks = List.of(layout.title(), layout.key(), layout.wheel(), layout.remove(), layout.add(), layout.nameLabel(), layout.name(),
                    layout.commandLabel(), layout.command(), layout.iconLabel(), layout.search(), layout.grid(), layout.reset(), layout.hint(), layout.done());
            for (int i = 0; i < blocks.size(); i++) {
                assertTrue(layout.sheet().contains(blocks.get(i)), at + " " + i + " " + blocks.get(i));
                assertFalse(layout.slime().intersects(blocks.get(i)), at + " " + i);
                for (int j = i + 1; j < blocks.size(); j++) assertFalse(blocks.get(i).intersects(blocks.get(j)), at + " " + i + " x " + j);
            }
        }
    }

    @Test
    void there_is_room_to_use_it() {
        for (int[] size : MenuLayoutTest.SIZES) {
            ShortcutsLayout layout = ShortcutsLayout.compute(size[0], size[1]);
            String at = size[0] + "x" + size[1];
            assertTrue(layout.wheel().w() == Wheel.SIZE && layout.wheel().h() == Wheel.SIZE, at);
            assertTrue(layout.columns() >= 7 && layout.rows() >= 3, at + " " + layout.columns() + "x" + layout.rows());
            assertTrue(layout.name().w() >= 130 && layout.key().w() >= 150, at + " " + layout.key());
            assertTrue(layout.grid().w() >= layout.columns() * ShortcutsLayout.CELL && layout.grid().h() >= layout.rows() * ShortcutsLayout.CELL, at);
        }
    }

    @Test
    void a_point_of_the_grid_is_a_cell() {
        ShortcutsLayout layout = ShortcutsLayout.compute(426, 240);
        Rect grid = layout.grid();
        assertTrue(layout.cell(grid.x() + 1, grid.y() + 1) == 0);
        assertTrue(layout.cell(grid.x() + ShortcutsLayout.CELL + 1, grid.y() + ShortcutsLayout.CELL + 1) == layout.columns() + 1);
        assertTrue(layout.cell(grid.x() - 1, grid.y()) == -1);
        assertTrue(layout.cell(grid.x() + layout.columns() * ShortcutsLayout.CELL + 1, grid.y()) == -1);
    }
}
