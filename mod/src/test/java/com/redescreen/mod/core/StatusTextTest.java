package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class StatusTextTest {

    static final ServerState CHECKING = new ServerState.Checking();
    static final ServerState OFFLINE = new ServerState.Offline();
    static final ServerState ONLINE = new ServerState.Online(216, 2026, 23);

    @Test
    void numbers_for_each_state() {
        assertEquals("1 jogador online", StatusText.players(new ServerState.Online(1, 20, 12)));
        assertEquals("216 jogadores online", StatusText.players(ONLINE));
        for (ServerState state : new ServerState[] { CHECKING, OFFLINE }) assertEquals("", StatusText.players(state));
    }

    @Test
    void absurd_numbers_stay_short() {
        ServerState crowded = new ServerState.Online(2_000_000_000, 5, 1);
        assertEquals("99999+ jogadores online", StatusText.players(crowded));
    }
}
