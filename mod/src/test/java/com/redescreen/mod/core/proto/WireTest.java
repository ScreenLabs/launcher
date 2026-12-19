package com.redescreen.mod.core.proto;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertThrows;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;

class WireTest {

    /** Monta mensagens à mão, no formato da tabela do protocolo 1. */
    private static final class Bytes {
        private final ByteArrayOutputStream out = new ByteArrayOutputStream();

        Bytes u8(int value) {
            out.write(value);
            return this;
        }

        Bytes i32(int value) {
            for (int shift = 24; shift >= 0; shift -= 8) {
                out.write(value >>> shift);
            }
            return this;
        }

        Bytes i64(long value) {
            for (int shift = 56; shift >= 0; shift -= 8) {
                out.write((int) (value >>> shift));
            }
            return this;
        }

        Bytes varint(int value) {
            int rest = value;
            while ((rest & ~0x7F) != 0) {
                out.write((rest & 0x7F) | 0x80);
                rest >>>= 7;
            }
            out.write(rest);
            return this;
        }

        Bytes zz(int value) {
            return varint((value << 1) ^ (value >> 31));
        }

        Bytes str(String text) {
            byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
            varint(bytes.length);
            out.writeBytes(bytes);
            return this;
        }

        Bytes raw(int... values) {
            for (int value : values) {
                out.write(value);
            }
            return this;
        }

        byte[] done() {
            return out.toByteArray();
        }
    }

    /** Cabeçalho de "abrir": token 9, Esc fecha, sem título, 100x50. */
    private static Bytes open() {
        return new Bytes().u8(0).i64(9).u8(1).varint(0).varint(100).varint(50);
    }

    private static byte[] resource(String name) throws IOException {
        try (InputStream in = WireTest.class.getResourceAsStream("/proto/" + name)) {
            return in.readAllBytes();
        }
    }

    private static UiOpen read(byte[] bytes) throws ProtocolException {
        return assertInstanceOf(Wire.ServerMessage.Open.class, Wire.read(bytes)).open();
    }

    private static void refused(byte[] bytes) {
        assertThrows(ProtocolException.class, () -> Wire.read(bytes));
    }

    @Test
    void the_shared_sample_reads_into_the_same_dump_the_server_wrote() throws Exception {
        String expected = new String(resource("sample-v1.txt"), StandardCharsets.UTF_8).replace("\r\n", "\n");
        assertEquals(expected, Dump.of(read(resource("sample-v1.bin"))));
    }

    @Test
    void the_sample_keeps_its_token_and_areas() throws Exception {
        UiOpen open = read(resource("sample-v1.bin"));
        assertEquals(7, open.token());
        assertEquals(3, open.hotspots().size());
        assertEquals(UiOpen.Kind.RUN_COMMAND, open.hotspots().get(2).kind());
        assertEquals("/spawn", open.hotspots().get(2).value());
        assertEquals(0, open.hotspots().get(0).group());
        assertEquals(-1, open.hotspots().get(1).group());
    }

    @Test
    void every_truncation_of_the_sample_is_refused() throws Exception {
        byte[] sample = resource("sample-v1.bin");
        for (int length = 0; length < sample.length; length++) {
            byte[] cut = Arrays.copyOf(sample, length);
            assertThrows(ProtocolException.class, () -> Wire.read(cut), "prefixo de " + length + " bytes");
        }
    }

    @Test
    void bytes_after_the_end_are_refused() throws Exception {
        byte[] sample = resource("sample-v1.bin");
        refused(Arrays.copyOf(sample, sample.length + 1));
    }

    @Test
    void a_minimal_screen_opens() throws Exception {
        UiOpen open = read(open().varint(0).varint(0).varint(0).varint(0).done());
        assertEquals(9, open.token());
        assertEquals(true, open.escape());
        assertEquals(List.of(), open.title().runs());
        assertEquals(100, open.width());
        assertEquals(50, open.height());
    }

    @Test
    void a_giant_count_is_refused_before_anything_is_allocated() {
        refused(open().varint(0).varint(Integer.MAX_VALUE).done());
        refused(open().varint(Integer.MAX_VALUE).done());
        refused(open().varint(0).varint(0).varint(Integer.MAX_VALUE).done());
        refused(open().varint(0).varint(0).varint(0).varint(Integer.MAX_VALUE).done());
        refused(new Bytes().u8(0).i64(9).u8(1).varint(Integer.MAX_VALUE).done());
    }

    @Test
    void counts_above_the_ceilings_are_refused_even_when_the_bytes_are_there() {
        Bytes fonts = open().varint(65);
        for (int i = 0; i < 65; i++) {
            fonts.str("a:b");
        }
        refused(fonts.varint(0).varint(0).varint(0).done());

        Bytes ops = open().varint(0).varint(8193);
        for (int i = 0; i < 8193; i++) {
            ops.u8(1).zz(0).zz(0).varint(1).varint(1).i32(-1);
        }
        refused(ops.varint(0).varint(0).done());
    }

    @Test
    void a_font_outside_the_table_is_refused() {
        refused(open().varint(1).str("a:b").varint(1)
            .u8(0).zz(0).zz(0).varint(1).str("x").i32(-1).u8(0)
            .varint(0).varint(0).done());
        refused(open().varint(1).str("a:b").varint(1)
            .u8(3).zz(0).zz(0).str("stone").u8(8).varint(1).str("S").i32(-1)
            .varint(0).varint(0).done());
        refused(new Bytes().u8(0).i64(9).u8(1)
            .varint(1).u8(64).str("Loja").varint(0)
            .varint(100).varint(50).varint(0).varint(0).varint(0).varint(0).done());
    }

    /** Um título de uma linha só, com `depth` traduções aninhadas pelos argumentos. */
    private static Bytes nested(int depth) {
        Bytes out = new Bytes().u8(0).i64(9).u8(1);
        for (int i = 0; i < depth; i++) {
            out.varint(1).u8(128).str("k").varint(1);
        }
        return out.varint(1).u8(0).str("x").varint(100).varint(50).varint(0).varint(0).varint(0).varint(0);
    }

    @Test
    void translation_arguments_reach_the_run() throws Exception {
        UiOpen open = read(new Bytes().u8(0).i64(9).u8(1)
            .varint(1).u8(128 | 1).str("attribute.modifier.plus.0").varint(2)
            .varint(1).u8(0).str("7")
            .varint(1).u8(128 | 32).str("attribute.name.attack_damage").i32(0xFFFF5555).varint(0)
            .varint(100).varint(50).varint(0).varint(0).varint(0).varint(0).done());

        UiOpen.Run run = open.title().runs().get(0);
        assertEquals(true, run.translate());
        assertEquals(true, run.bold());
        assertEquals(2, run.args().size());
        assertEquals("7", run.args().get(0).runs().get(0).text());
        assertEquals(List.of(), run.args().get(0).runs().get(0).args());
        assertEquals("attribute.name.attack_damage", run.args().get(1).runs().get(0).text());
        assertEquals(Integer.valueOf(0xFFFF5555), run.args().get(1).runs().get(0).color());
    }

    @Test
    void arguments_too_deep_or_too_many_are_refused() throws Exception {
        assertEquals(1, read(nested(3).done()).title().runs().size());
        refused(nested(4).done());

        Bytes many = new Bytes().u8(0).i64(9).u8(1).varint(1).u8(128).str("k").varint(9);
        for (int i = 0; i < 9; i++) {
            many.varint(0);
        }
        refused(many.varint(100).varint(50).varint(0).varint(0).varint(0).varint(0).done());
    }

    @Test
    void a_font_outside_the_table_inside_an_argument_is_refused() {
        refused(new Bytes().u8(0).i64(9).u8(1)
            .varint(1).u8(128).str("k").varint(1)
            .varint(1).u8(64).str("x").varint(0)
            .varint(100).varint(50).varint(0).varint(0).varint(0).varint(0).done());
    }

    @Test
    void a_box_outside_the_list_is_refused() {
        refused(open().varint(0).varint(0)
            .varint(1).zz(0).zz(0).varint(5).varint(5)
            .varint(1).zz(0).zz(0).varint(5).varint(5).u8(0).str("").varint(2).varint(0)
            .done());
    }

    @Test
    void unknown_kinds_are_refused() {
        refused(new byte[0]);
        refused(new byte[] {2});
        refused(open().varint(0).varint(1).u8(5).done());
        refused(open().varint(0).varint(0).varint(0)
            .varint(1).zz(0).zz(0).varint(5).varint(5).u8(5).str("").varint(0).varint(0).done());
    }

    @Test
    void sizes_outside_the_limits_are_refused() {
        refused(new Bytes().u8(0).i64(9).u8(1).varint(0).varint(0).varint(50).varint(0).varint(0).varint(0).varint(0).done());
        refused(new Bytes().u8(0).i64(9).u8(1).varint(0).varint(1025).varint(50).varint(0).varint(0).varint(0).varint(0).done());
        refused(new Bytes().u8(0).i64(9).u8(1).varint(0).varint(100).varint(8193).varint(0).varint(0).varint(0).varint(0).done());
        refused(new byte[Wire.MAX_BYTES + 1]);
    }

    @Test
    void broken_text_and_numbers_are_refused() {
        refused(open().varint(1).raw(2, 0xC3, 0x28).varint(0).varint(0).varint(0).done());
        refused(open().raw(0x80, 0x80, 0x80, 0x80, 0x80, 0x01).done());
        refused(open().raw(0xFF, 0xFF, 0xFF, 0xFF, 0x0F).done());
    }

    @Test
    void close_carries_the_token() throws Exception {
        Wire.ServerMessage message = Wire.read(new Bytes().u8(1).i64(42).done());
        assertEquals(42, assertInstanceOf(Wire.ServerMessage.Close.class, message).token());
        refused(new Bytes().u8(1).i64(42).u8(0).done());
        refused(new Bytes().u8(1).i32(42).done());
    }

    @Test
    void the_client_messages_follow_the_table() {
        assertArrayEquals(new Bytes().u8(1).str("0.2.0").done(), Wire.hello("0.2.0"));
        assertArrayEquals(new Bytes().u8(0).i64(5).raw(0xAC, 0x02).done(), Wire.click(5, 300));
        assertArrayEquals(new Bytes().u8(1).i64(-2).done(), Wire.closed(-2));
    }

    @Test
    void a_long_mod_version_is_cut_to_what_the_server_accepts() {
        byte[] hello = Wire.hello("v".repeat(100));
        assertEquals(2 + 64, hello.length);
    }
}
