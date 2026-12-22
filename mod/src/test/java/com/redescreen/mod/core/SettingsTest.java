package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class SettingsTest {

    @Test
    void the_hud_starts_off() {
        assertFalse(Settings.DEFAULT.hud());
        assertTrue(Settings.DEFAULT.items().get(HudItem.FPS).on());
        assertFalse(Settings.DEFAULT.items().get(HudItem.KEYS).on());
    }

    @Test
    void what_is_saved_is_what_is_read() {
        Settings changed = Settings.DEFAULT.withHud(true).withZoom(false).withZoomFactor(6).withMention(false)
                .withMentionSound(false).withShortcuts(false).withWheelSeen(true).withWheel(java.util.List.of(new Shortcut("Warp", "warp mina", "minecraft:compass"))).withItem(HudItem.PING, new Settings.Spot(false, Settings.Side.MIDDLE, -12, Settings.Side.END, 30));
        assertEquals(changed, Settings.parse(changed.toJson()));
    }

    @Test
    void the_colors_of_a_piece_are_saved_apart_from_its_place() {
        Settings painted = Settings.DEFAULT.withLook(HudItem.COORDS, Settings.Look.PLAIN.with(HudPart.MAIN, 0x00FF7A).with(HudPart.DETAIL, 0xFF102030));
        assertEquals(0xFF00FF7A, painted.looks().get(HudItem.COORDS).of(HudPart.MAIN));
        assertEquals(Settings.Look.PLAIN, painted.looks().get(HudItem.FPS));
        assertEquals(painted, Settings.parse(painted.toJson()));
        assertEquals(painted.looks(), painted.withItem(HudItem.COORDS, HudItem.COORDS.start().withOn(false)).withZoom(false).withHud(true).looks());
        assertEquals(Settings.DEFAULT, painted.withLook(HudItem.COORDS, Settings.Look.PLAIN));
    }

    @Test
    void the_moving_colors_are_saved_by_name() {
        Settings painted = Settings.DEFAULT.withLook(HudItem.KEYS, Settings.Look.PLAIN.with(HudPart.DETAIL, Rainbow.RGB));
        assertEquals(Rainbow.RGB, painted.color(HudItem.KEYS, HudPart.DETAIL));
        assertTrue(painted.toJson().contains("\"detail\": \"rgb\""), painted.toJson());
        assertEquals(painted, Settings.parse(painted.toJson()));
        assertEquals(painted, Settings.parse(painted.toJson().replace("\"rgb\"", "\"RGB\"")));
    }

    @Test
    void a_color_that_cannot_be_read_is_the_default_one() {
        Settings read = Settings.parse("{\"hud\":{\"items\":{\"fps\":{\"color\":\"azul\",\"detail\":\"#0af\"},\"ping\":{\"color\":7,\"detail\":[]}}}}");
        assertEquals(new Settings.Look(null, 0xFF00AAFF), read.looks().get(HudItem.FPS));
        assertEquals(Settings.Look.PLAIN, read.looks().get(HudItem.PING));
        assertFalse(Settings.DEFAULT.toJson().contains("color"), "sem escolha, nada vai para o arquivo");
    }

    @Test
    void broken_files_are_the_default() {
        for (String broken : new String[] { null, "", "{", "[]", "null", "{\"hud\":3,\"zoom\":[]}" })
            assertEquals(Settings.DEFAULT, Settings.parse(broken), broken);
    }

    @Test
    void a_bad_field_does_not_take_the_good_ones_with_it() {
        Settings read = Settings.parse("{\"hud\":{\"on\":true,\"items\":{\"fps\":{\"on\":\"x\",\"h\":\"end\",\"dx\":\"a\",\"v\":7,\"dy\":90000},\"nada\":{\"on\":true}}},\"zoom\":{\"on\":false,\"factor\":\"muito\"}}");
        assertTrue(read.hud());
        assertFalse(read.zoom());
        assertEquals(4, read.zoomFactor());
        assertEquals(new Settings.Spot(true, Settings.Side.END, 4, Settings.Side.START, Settings.MAX_OFFSET), read.items().get(HudItem.FPS));
        assertEquals(Settings.DEFAULT.items().get(HudItem.PING), read.items().get(HudItem.PING));
    }

    @Test
    void without_own_shortcuts_the_server_ones_are_used() {
        java.util.List<Shortcut> server = ModConfig.DEFAULT.shortcuts();
        assertEquals(server, Settings.DEFAULT.wheelOr(server));
        assertEquals(server, Settings.parse("{\"shortcuts\":{\"list\":[]}}").wheelOr(server));
        assertEquals(server, Settings.parse("{\"shortcuts\":{\"list\":\"x\"}}").wheelOr(server));
        assertEquals("x", Settings.parse("{\"shortcuts\":{\"list\":[{\"label\":\"X\",\"command\":\"x\"}]}}").wheelOr(server).get(0).command());
        assertEquals(Settings.DEFAULT, Settings.DEFAULT.withWheel(java.util.List.of(new Shortcut("X", "x", null))).withWheel(null));
    }

    @Test
    void numbers_stay_in_range() {
        assertEquals(10, Settings.parse("{\"zoom\":{\"factor\":900}}").zoomFactor());
        assertEquals(4, Settings.parse("{\"zoom\":{\"factor\":NaN}}").zoomFactor());
        assertEquals(2, Settings.DEFAULT.withZoomFactor(0).zoomFactor());
    }

    @Test
    void a_file_that_is_not_an_object_is_not_readable() {
        assertTrue(Settings.readable(Settings.DEFAULT.toJson()));
        assertTrue(Settings.readable("{}"));
        for (String broken : new String[] { null, "", "{\"hud\":", "[]", "texto" }) assertFalse(Settings.readable(broken), broken);
    }
}
