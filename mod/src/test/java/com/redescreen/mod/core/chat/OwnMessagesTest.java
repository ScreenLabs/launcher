package com.redescreen.mod.core.chat;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class OwnMessagesTest {

    @Test
    void my_message_comes_back_dressed_by_the_server() {
        OwnMessages own = new OwnMessages();
        own.sent(" oi gente ", 0);
        assertTrue(own.takeIfOwn("[VIP] Ana: oi gente", "Ana", 300));
        assertFalse(own.takeIfOwn("[VIP] Ana: oi gente", "Ana", 400));
    }

    @Test
    void someone_quoting_me_is_not_me() {
        OwnMessages own = new OwnMessages();
        own.sent("oi", 0);
        assertFalse(own.takeIfOwn("Beto: oi Ana", "Ana", 100));
        assertFalse(own.takeIfOwn("Beto: oi", "Ana", 100));
    }

    @Test
    void saying_my_own_nick_is_still_me() {
        OwnMessages own = new OwnMessages();
        own.sent("eu sou a Ana", 0);
        assertFalse(own.takeIfOwn("Beto: eu sou a Ana", "Ana", 100), "o nick precisa vir antes do texto");
        assertTrue(own.takeIfOwn("Ana: eu sou a Ana", "Ana", 200));
    }

    @Test
    void an_old_message_is_forgotten() {
        OwnMessages own = new OwnMessages();
        own.sent("oi", 0);
        assertFalse(own.takeIfOwn("Ana: oi", "Ana", 10_001));
    }

    @Test
    void two_messages_in_a_row_are_both_mine() {
        OwnMessages own = new OwnMessages();
        own.sent("um", 0);
        own.sent("dois", 10);
        assertTrue(own.takeIfOwn("Ana: um", "Ana", 100));
        assertTrue(own.takeIfOwn("Ana: dois", "Ana", 110));
    }
}
