package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.Collections;
import java.util.List;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;
import org.junit.jupiter.api.Test;

class ModConfigTest {

    @Test
    void reads_name_and_address() {
        ModConfig config = ModConfig.parse("{\"server\":{\"name\":\"Teste\",\"address\":\"localhost:25565\"}}");
        assertEquals(new ModConfig("Teste", "localhost:25565"), config);
    }

    @Test
    void broken_json_is_the_default() {
        for (String broken : List.of("{", "", "[]", "null", "{\"server\":3}", "{\"server\":{\"name\":7,\"address\":[]}}"))
            assertEquals(ModConfig.DEFAULT, ModConfig.parse(broken), broken);
        assertEquals(ModConfig.DEFAULT, ModConfig.parse(null));
    }

    @Test
    void a_bad_address_keeps_the_default_address_only() {
        assertEquals(new ModConfig("X", "redescreen.com"), ModConfig.parse("{\"server\":{\"name\":\"X\",\"address\":\"a b\"}}"));
        assertEquals(new ModConfig("X", "redescreen.com"), ModConfig.parse("{\"server\":{\"name\":\"X\",\"address\":\"  \"}}"));
        String huge = "a".repeat(256);
        assertEquals(new ModConfig("X", "redescreen.com"), ModConfig.parse("{\"server\":{\"name\":\"X\",\"address\":\"" + huge + "\"}}"));
    }

    @Test
    void a_blank_name_keeps_the_default_name_only() {
        assertEquals(new ModConfig("Rede Screen", "play.exemplo.com"), ModConfig.parse("{\"server\":{\"name\":\" \",\"address\":\"play.exemplo.com\"}}"));
    }

    @Test
    void a_long_name_is_cut() {
        ModConfig config = ModConfig.parse("{\"server\":{\"name\":\"" + "n".repeat(40) + "\",\"address\":\"a.com\"}}");
        assertEquals("n".repeat(32), config.serverName());
    }

    @Test
    void knows_its_own_server_however_the_address_is_written() {
        ModConfig config = new ModConfig("Rede Screen", "redescreen.com");
        for (String same : List.of("redescreen.com", "RedeScreen.com", " redescreen.com ", "redescreen.com:25565", "redescreen.com."))
            assertTrue(config.isServer(same), same);
        for (String other : List.of("", "outro.com", "redescreen.com:25566", "jogar.redescreen.com", "redescreen.com.br"))
            assertFalse(config.isServer(other), other);
        assertFalse(config.isServer(null));
        assertTrue(new ModConfig("Teste", "LocalHost:25565").isServer("localhost"));
    }

    @Test
    void reads_shortcuts_and_drops_the_bad_ones() {
        ModConfig config = ModConfig.parse("""
                {"shortcuts":[{"label":"Spawn","command":"/spawn"},{"label":"","command":"x"},
                {"label":"Ruim","command":"a\\nb"},{"label":"Nada","command":"/ "},{"label":"Longe demais para caber","command":"x"},7]}""");
        assertEquals(List.of(new Shortcut("Spawn", "spawn", null), new Shortcut("Longe demais par", "x", null)), config.shortcuts());
        assertEquals("redescreen.com", config.serverAddress());
    }

    @Test
    void without_a_list_the_default_shortcuts_are_used() {
        for (String json : List.of("{}", "{\"shortcuts\":3}", "{"))
            assertEquals(List.of("spawn", "home", "loja", "kits"), ModConfig.parse(json).shortcuts().stream().map(Shortcut::command).toList(), json);
        assertEquals(List.of(), ModConfig.parse("{\"shortcuts\":[]}").shortcuts());
    }

    @Test
    void there_are_at_most_eight_shortcuts() {
        String one = "{\"label\":\"A\",\"command\":\"a\"}";
        String json = "{\"shortcuts\":[" + String.join(",", Collections.nCopies(12, one)) + "]}";
        assertEquals(8, ModConfig.parse(json).shortcuts().size());
    }

    @Test
    void another_address_keeps_the_rest() {
        ModConfig config = ModConfig.parse("{\"shortcuts\":[]}").withAddress("localhost");
        assertEquals("localhost", config.serverAddress());
        assertEquals(List.of(), config.shortcuts());
    }

    @Test
    void an_icon_is_an_item_of_the_game_or_nothing() {
        String json = "{\"shortcuts\":[{\"label\":\"A\",\"command\":\"a\",\"icon\":\"%s\"}]}";
        assertEquals("minecraft:compass", ModConfig.parse(json.formatted("compass")).shortcuts().get(0).icon());
        assertEquals("outro:coisa/x", ModConfig.parse(json.formatted("outro:coisa/x")).shortcuts().get(0).icon());
        for (String bad : List.of("", "Com Espaco", "a:b:c", "x".repeat(100))) assertNull(ModConfig.parse(json.formatted(bad)).shortcuts().get(0).icon(), bad);
    }
}
