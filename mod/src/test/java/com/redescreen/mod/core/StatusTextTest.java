package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class StatusTextTest {

    static final ServerState CHECKING = new ServerState.Checking();
    static final ServerState OFFLINE = new ServerState.Offline();
    static final ServerState ONLINE = new ServerState.Online(216, 2026, 23);

    @Test
    void pill_for_each_state() {
        assertEquals("Rede Screen · conferindo…", StatusText.pill(CHECKING, "Rede Screen"));
        assertEquals("Rede Screen · 216 online · 23 ms", StatusText.pill(ONLINE, "Rede Screen"));
        assertEquals("Rede Screen · fora do ar", StatusText.pill(OFFLINE, "Rede Screen"));
    }

    @Test
    void numbers_for_each_state() {
        assertEquals("216", StatusText.players(ONLINE));
        for (ServerState state : new ServerState[] { CHECKING, OFFLINE }) assertEquals("—", StatusText.players(state));
    }

    @Test
    void absurd_numbers_stay_short() {
        ServerState crowded = new ServerState.Online(2_000_000_000, 5, 1);
        assertEquals("99999+", StatusText.players(crowded));
        String pill = StatusText.pill(new ServerState.Online(2_000_000_000, 5, 9_999_999), "Rede Screen");
        assertTrue(pill.length() <= 48, pill);
    }

    @Test
    void dot_colors() {
        assertEquals(0xFF9C9CA6, StatusText.dot(CHECKING));
        assertEquals(0xFF4ADE80, StatusText.dot(ONLINE));
        assertEquals(0xFFF87171, StatusText.dot(OFFLINE));
    }
}
