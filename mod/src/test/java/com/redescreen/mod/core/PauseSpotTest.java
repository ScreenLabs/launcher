package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

class PauseSpotTest {

    /** As cinco linhas de botões do jogo, a primeira em {@code top}. */
    private static List<Rect> menu(int width, int top) {
        List<Rect> rows = new ArrayList<>();
        for (int i = 0; i < 5; i++) rows.add(new Rect(width / 2 - 102, top + i * 24, 204, 20));

        return rows;
    }

    @Test
    void goes_right_below_the_buttons_of_the_game() {
        assertEquals(new Rect(58, 188, 204, 20), PauseSpot.place(menu(320, 68), 320, 240));
    }

    @Test
    void a_button_in_a_corner_does_not_push_it_down() {
        List<Rect> taken = menu(427, 60);
        taken.add(new Rect(4, 216, 20, 20));
        assertEquals(180, PauseSpot.place(taken, 427, 240).y());
    }

    @Test
    void without_room_below_it_goes_to_a_free_corner() {
        List<Rect> taken = menu(320, 110);
        taken.add(new Rect(0, 0, 60, 30));
        Rect spot = PauseSpot.place(taken, 320, 240);
        assertTrue(new Rect(0, 0, 320, 240).contains(spot));
        for (Rect other : taken) assertTrue(!spot.intersects(other), "" + spot);
    }

    @Test
    void without_any_room_there_is_no_button() {
        assertNull(PauseSpot.place(List.of(new Rect(0, 0, 320, 240)), 320, 240));
    }
}
