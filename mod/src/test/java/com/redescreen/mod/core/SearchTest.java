package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class SearchTest {

    @Test
    void accents_and_case_do_not_matter() {
        assertTrue(Search.matches("bussola", "Bússola", "minecraft:compass"));
        assertTrue(Search.matches("BÚSSOLA", "bussola", "minecraft:compass"));
        assertTrue(Search.matches("", "Bússola", "minecraft:compass"));
    }

    @Test
    void every_word_has_to_match_in_any_order() {
        assertTrue(Search.matches("ferro picareta", "Picareta de ferro", "minecraft:iron_pickaxe"));
        assertFalse(Search.matches("ouro picareta", "Picareta de ferro", "minecraft:iron_pickaxe"));
    }

    @Test
    void the_id_also_works() {
        assertTrue(Search.matches("iron_pick", "Picareta de ferro", "minecraft:iron_pickaxe"));
        assertTrue(Search.matches("iron pickaxe", "Picareta de ferro", "minecraft:iron_pickaxe"));
        assertFalse(Search.matches("minecraft", "Picareta de ferro", "minecraft:iron_pickaxe"));
    }
}
