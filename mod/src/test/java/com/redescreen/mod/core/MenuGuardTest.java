package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class MenuGuardTest {

    @Test
    void starts_active_with_no_reason() {
        MenuGuard guard = new MenuGuard();
        assertTrue(guard.active());
        assertNull(guard.reason());
    }

    @Test
    void a_failure_turns_it_off_and_keeps_the_first_reason() {
        MenuGuard guard = new MenuGuard();
        guard.fail("init", new IllegalStateException("sem fonte"));
        guard.fail("render", new RuntimeException("outra"));
        assertFalse(guard.active());
        assertEquals("init: sem fonte", guard.reason());
    }

    @Test
    void a_failure_without_message_names_the_exception() {
        MenuGuard guard = new MenuGuard();
        guard.fail("render", new NullPointerException());
        assertEquals("render: NullPointerException", guard.reason());
    }
}
