package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import com.google.gson.JsonArray;
import com.google.gson.JsonParser;
import java.util.Collections;
import java.util.List;
import org.junit.jupiter.api.Test;

class ShortcutTest {

    @Test
    void what_the_player_types_is_cleaned() {
        assertEquals(new Shortcut("Meu clã", "clan home", "minecraft:shield"), Shortcut.of("  Meu clã ", " /clan home ", "shield"));
        assertEquals(new Shortcut("A", "a", null), Shortcut.of("A", "a", "Não É Item"));
    }

    @Test
    void without_a_name_it_is_named_after_the_command() {
        assertEquals(new Shortcut("Warp", "warp mina", null), Shortcut.of(" ", "/warp mina", null));
    }

    @Test
    void without_a_command_there_is_no_shortcut() {
        for (String command : new String[] { null, "", "  ", "/", "/ ", "a\nb", "x".repeat(101) }) assertNull(Shortcut.of("A", command, null), command);
    }

    @Test
    void a_long_name_is_cut() {
        assertEquals(Shortcut.MAX_LABEL, Shortcut.of("x".repeat(40), "a", null).label().length());
    }

    @Test
    void a_list_survives_being_saved() {
        List<Shortcut> list = List.of(new Shortcut("Warp", "warp mina", "minecraft:iron_pickaxe"), new Shortcut("Sem ícone", "x", null));
        assertEquals(list, Shortcut.read(JsonParser.parseString(Shortcut.write(list).toString()).getAsJsonArray()));
    }

    @Test
    void there_are_at_most_eight() {
        JsonArray list = Shortcut.write(Collections.nCopies(12, new Shortcut("A", "a", null)));
        assertEquals(Shortcut.MAX, Shortcut.read(list).size());
    }

    @Test
    void only_the_first_word_is_the_command_name() {
        assertEquals("warp", new Shortcut("A", "warp mina 2", null).name());
        assertEquals("spawn", new Shortcut("A", "spawn", null).name());
    }

    @Test
    void a_saved_shortcut_without_a_name_is_named_after_its_command() {
        assertEquals(List.of(new Shortcut("Warp", "warp mina", null)), Shortcut.read(JsonParser.parseString("[{\"command\":\"warp mina\"}]").getAsJsonArray()));
    }

    @Test
    void erasing_the_only_command_keeps_the_wheel_from_before() {
        List<Shortcut> server = List.of(new Shortcut("Spawn", "spawn", null));
        List<Shortcut> before = List.of(new Shortcut("Mina", "warp mina", null));
        assertEquals(before, Shortcut.kept(List.of(), before, server));
        assertNull(Shortcut.kept(List.of(), null, server), "nunca tinha mexido");
    }

    @Test
    void a_wheel_equal_to_the_one_of_the_server_follows_it() {
        List<Shortcut> server = List.of(new Shortcut("Spawn", "spawn", null));
        List<Shortcut> mine = List.of(new Shortcut("Mina", "warp mina", null));
        assertNull(Shortcut.kept(server, mine, server));
        assertEquals(mine, Shortcut.kept(mine, null, server));
    }
}
