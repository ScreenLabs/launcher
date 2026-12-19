package com.redescreen.mod.core.ui;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class ScreenLifeTest {

    @Test
    void a_new_screen_is_alive() {
        assertFalse(new ScreenLife().over());
    }

    @Test
    void the_server_is_told_about_a_close_only_once() {
        ScreenLife life = new ScreenLife();

        assertTrue(life.tellClosed());
        assertFalse(life.tellClosed());
        assertTrue(life.over());
    }

    @Test
    void a_close_that_came_from_the_server_is_not_told_back() {
        ScreenLife life = new ScreenLife();

        life.closedByServer();

        assertTrue(life.over());
        assertFalse(life.tellClosed());
    }

    @Test
    void a_redraw_from_the_server_brings_the_screen_back_to_life() {
        ScreenLife life = new ScreenLife();

        life.tellClosed();
        life.redrawn();

        assertFalse(life.over());
        assertTrue(life.tellClosed());
    }
}
