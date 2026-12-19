package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class StatusTrackerTest {

    @Test
    void starts_checking_and_wants_a_ping() {
        StatusTracker tracker = new StatusTracker();
        assertEquals(new ServerState.Checking(), tracker.state());
        assertTrue(tracker.shouldPing(0));
    }

    @Test
    void does_not_ping_again_while_one_is_pending() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        assertFalse(tracker.shouldPing(1));
        assertFalse(tracker.shouldPing(9_000));
    }

    @Test
    void pings_again_after_thirty_seconds() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.succeeded(216, 2026, 23);
        assertFalse(tracker.shouldPing(29_999));
        assertTrue(tracker.shouldPing(30_000));
    }

    @Test
    void keeps_the_last_answer_while_asking_again() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.succeeded(216, 2026, 23);
        tracker.started(30_000);
        assertEquals(new ServerState.Online(216, 2026, 23), tracker.state());
    }

    @Test
    void a_failed_ping_is_offline() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.failed();
        assertEquals(new ServerState.Offline(), tracker.state());
        assertFalse(tracker.shouldPing(10));
        assertTrue(tracker.shouldPing(30_000));
    }

    @Test
    void a_ping_that_never_answers_becomes_offline() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.tick(10_000);
        assertEquals(new ServerState.Checking(), tracker.state());
        tracker.tick(10_001);
        assertEquals(new ServerState.Offline(), tracker.state());
        assertTrue(tracker.shouldPing(30_000));
    }

    @Test
    void an_answer_that_arrives_after_the_timeout_still_counts() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.tick(10_001);
        tracker.succeeded(5, 10, 9_000);
        assertEquals(new ServerState.Online(5, 10, 9_000), tracker.state());
    }

    @Test
    void nonsense_numbers_are_clamped() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.succeeded(-5, -1, -10);
        assertEquals(new ServerState.Online(0, 0, 0), tracker.state());
    }

    @Test
    void a_cancelled_ping_keeps_the_last_answer_and_asks_again_right_away() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        tracker.succeeded(12, 100, 40);
        tracker.started(30_000);
        tracker.cancelled();
        tracker.tick(60_000);
        assertEquals(new ServerState.Online(12, 100, 40), tracker.state(), "o prazo de um ping cancelado não derruba o servidor");
        assertTrue(tracker.shouldPing(30_001));
    }

    @Test
    void a_ping_that_cannot_connect_is_offline() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        Exception error = tracker.attempt(() -> {
            throw new java.net.ConnectException("Connection refused");
        });
        assertEquals(new ServerState.Offline(), tracker.state());
        assertTrue(error instanceof java.net.ConnectException);
        assertTrue(tracker.shouldPing(30_000), "o ping recusado não fica pendente");
    }

    @Test
    void a_ping_that_runs_fine_changes_nothing_by_itself() {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        assertEquals(null, tracker.attempt(() -> {
        }));
        assertEquals(new ServerState.Checking(), tracker.state());
        assertFalse(tracker.shouldPing(1), "a resposta ainda vai chegar");
    }

    @Test
    void the_screen_can_read_the_status_while_a_ping_is_still_connecting() throws Exception {
        StatusTracker tracker = new StatusTracker();
        tracker.started(0);
        boolean[] read = new boolean[1];
        tracker.attempt(() -> {
            Thread reader = new Thread(() -> read[0] = tracker.state() != null);
            reader.start();
            reader.join(2_000);
        });
        assertTrue(read[0], "ler o status não espera o ping terminar");
    }
}
