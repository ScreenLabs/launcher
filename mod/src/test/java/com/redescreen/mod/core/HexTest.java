package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import org.junit.jupiter.api.Test;

class HexTest {

    @Test
    void reads_a_color_with_or_without_the_hash() {
        assertEquals(0xFFFF9F1A, Hex.parse("#FF9F1A"));
        assertEquals(0xFFFF9F1A, Hex.parse(" ff9f1a "));
        assertEquals(0xFFFF9900, Hex.parse("#f90"));
    }

    @Test
    void anything_else_is_not_a_color() {
        for (String wrong : new String[] { null, "", "#", "#12", "#12345", "#1234567", "laranja", "#GG0000", "+12345", "-12345" }) assertNull(Hex.parse(wrong), wrong);
    }

    @Test
    void writes_what_it_reads() {
        assertEquals("#00FF7A", Hex.text(0xFF00FF7A));
        assertEquals(0xFF00FF7A, Hex.parse(Hex.text(0x0000FF7A)));
    }

    @Test
    void the_letters_on_a_color_can_be_read() {
        assertEquals(Paint.ON_PRIMARY, Hex.inkOn(Paint.PRIMARY));
        assertEquals(Paint.ON_PRIMARY, Hex.inkOn(0xFFFFFFFF));
        assertEquals(Paint.INK, Hex.inkOn(0xFF1B2A8A));
        assertEquals(Paint.INK, Hex.inkOn(0xFF000000));
    }
}
