package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class WheelTest {

    @Test
    void the_first_slice_is_up_and_they_go_clockwise() {
        assertEquals(0, Wheel.pick(0, -50, 4));
        assertEquals(1, Wheel.pick(50, 0, 4));
        assertEquals(2, Wheel.pick(0, 50, 4));
        assertEquals(3, Wheel.pick(-50, 0, 4));
    }

    @Test
    void the_middle_picks_nothing() {
        assertEquals(-1, Wheel.pick(5, 5, 4));
        assertEquals(-1, Wheel.pick(0, 1 - Wheel.INNER, 4), "soltar em qualquer ponto do buraco desiste");
        assertEquals(-1, Wheel.pick(0, -50, 0));
    }

    @Test
    void every_slice_is_picked_and_painted_around_its_icon() {
        for (int count = 1; count <= 8; count++) {
            for (int i = 0; i < count; i++) {
                int[] at = Wheel.spot(i, count, Wheel.ICONS);
                assertEquals(i, Wheel.pick(at[0], at[1], count), count + "/" + i);
                assertEquals(i, Wheel.slice(at[0], at[1], count, 0), count + "/" + i);
            }
        }
    }

    @Test
    void slices_have_a_gap_between_them_and_none_reaches_the_middle_or_outside() {
        assertEquals(-1, Wheel.slice(50, -50, 4, 0), "a divisa entre a primeira e a segunda");
        assertEquals(-1, Wheel.slice(0, -20, 4, 0));
        assertEquals(-1, Wheel.slice(0, -Wheel.OUTER - 1, 4, 0));
        assertEquals(0, Wheel.slice(0, -Wheel.OUTER - 1, 4, 3), "a escolhida cresce para fora");
        assertEquals(0, Wheel.slice(50, 0, 1, 0), "uma só é o anel inteiro");
    }

    @Test
    void the_wheel_and_its_name_fit_the_smallest_screen() {
        assertTrue(Wheel.SIZE + 2 * Wheel.NAME_HEIGHT <= MenuLayout.MIN_HEIGHT);
        assertTrue(Wheel.OUTER + 3 <= Wheel.SIZE / 2);
        // A fileira da armadura do jogo começa 49 pixels acima da borda de baixo.
        assertTrue(MenuLayout.MIN_HEIGHT / 2 + Wheel.OUTER + 3 <= MenuLayout.MIN_HEIGHT - 49);
    }

    @Test
    void the_wheel_stays_above_the_name_of_the_held_item() {
        // O jogo escreve o nome do item 59 pixels acima da borda de baixo.
        assertTrue(MenuLayout.MIN_HEIGHT / 2 - Wheel.LIFT + Wheel.OUTER + 3 < MenuLayout.MIN_HEIGHT - 59);
        assertTrue(MenuLayout.MIN_HEIGHT / 2 - Wheel.LIFT - Wheel.SIZE / 2 - Wheel.NAME_HEIGHT >= 0);
        assertEquals(-1, Wheel.pick(0, Wheel.LIFT, 8), "o mouse começa no meio da tela, que ainda é o buraco");
    }
}
