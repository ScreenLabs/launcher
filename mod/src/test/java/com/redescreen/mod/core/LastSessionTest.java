package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class LastSessionTest {

    @Test
    void nobody_played_yet_so_there_is_nowhere_to_return_from() {
        assertFalse(new LastSession().takeReturnToMenu());
    }

    @Test
    void leaving_the_screen_server_returns_to_the_menu_once() {
        LastSession session = new LastSession();
        session.joined(true);
        assertTrue(session.takeReturnToMenu());
        assertFalse(session.takeReturnToMenu(), "a resposta vale uma vez só");
    }

    @Test
    void another_server_after_the_screen_one_forgets_it() {
        LastSession session = new LastSession();
        session.joined(true);
        session.joined(false);
        assertFalse(session.takeReturnToMenu());
    }
}
