package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Random;
import org.junit.jupiter.api.Test;

class PhrasesTest {

    @Test
    void never_says_the_same_thing_twice_in_a_row() {
        String last = null;
        Random random = new Random(7);
        for (int i = 0; i < 200; i++) {
            String next = Phrases.next(last, random);
            assertNotEquals(last, next);
            last = next;
        }
    }

    @Test
    void phrases_fit_the_bubble() {
        assertTrue(Phrases.ALL.size() >= 8);
        Phrases.ALL.forEach(phrase -> assertTrue(phrase.length() <= 32, phrase));
    }
}
