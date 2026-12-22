package com.redescreen.mod.core.chat;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.redescreen.mod.core.chat.Mention.Piece;
import java.util.List;
import org.junit.jupiter.api.Test;

class MentionTest {

    @Test
    void finds_the_nick_as_a_whole_word_in_any_case() {
        assertEquals(List.of(new Piece(0, "oi ", false), new Piece(0, "ANA", true), new Piece(0, "!", false)), Mention.split(List.of("oi ANA!"), "Ana"));
        for (String no : List.of("banana", "Ana_2 entrou", "xAna", ""))
            assertTrue(Mention.split(List.of(no), "Ana").isEmpty(), no);
    }

    @Test
    void finds_every_time_it_is_said() {
        assertEquals(2, Mention.split(List.of("ana, anab, ana"), "Ana").stream().filter(Piece::hit).count());
    }

    @Test
    void finds_a_nick_cut_by_colours() {
        assertEquals(List.of(new Piece(0, "oi ", false), new Piece(0, "An", true), new Piece(1, "a", true), new Piece(1, " vem", false)),
                Mention.split(List.of("oi An", "a vem"), "Ana"));
    }

    @Test
    void a_letter_that_changes_size_in_another_case_does_not_move_the_match() {
        assertEquals(List.of(new Piece(0, "İİ ", false), new Piece(0, "ana", true)), Mention.split(List.of("İİ ana"), "Ana"));
    }

    @Test
    void a_nick_is_text_and_not_a_pattern() {
        assertTrue(Mention.split(List.of("oi"), ".").isEmpty());
        assertTrue(Mention.split(List.of("oi"), "").isEmpty());
    }

    @Test
    void game_notices_do_not_count() {
        for (String yes : new String[] { null, "chat.type.text", "chat.type.announcement", "chat.type.team.text", "commands.message.display.incoming" })
            assertTrue(Mention.counts(yes), yes);
        for (String no : List.of("multiplayer.player.joined", "death.attack.mob", "chat.type.advancement.task", "commands.give.success.single", "screenshot.success", "commands.message.display.outgoing"))
            assertFalse(Mention.counts(no), no);
    }

    @Test
    void whoever_speaks_is_not_being_mentioned() {
        for (String mine : List.of("[VIP] Ana: oi ☺", "<Ana> oi", "[12:30] Ana: oi", "Ana » oi", "[Ana → Beto] oi", "Ana: Ana aqui"))
            assertTrue(Mention.speaks(mine, "Ana"), mine);
        for (String other : List.of("Beto: oi Ana", "<Beto> Ana: vem", "[Beto → Ana] oi", "Ana, vem cá", "Aviso: Ana ganhou", "Beto: banana", "oi"))
            assertFalse(Mention.speaks(other, "Ana"), other);
    }
}
