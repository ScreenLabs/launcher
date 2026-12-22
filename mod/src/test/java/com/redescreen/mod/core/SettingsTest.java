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
                .withMentionSound(false).withShortcuts(false).withItem(HudItem.PING, new Settings.Spot(false, 0.25, 1));
        assertEquals(changed, Settings.parse(changed.toJson()));
    }

    @Test
    void broken_files_are_the_default() {
        for (String broken : new String[] { null, "", "{", "[]", "null", "{\"hud\":3,\"zoom\":[]}" })
            assertEquals(Settings.DEFAULT, Settings.parse(broken), broken);
    }

    @Test
    void a_bad_field_does_not_take_the_good_ones_with_it() {
        Settings read = Settings.parse("{\"hud\":{\"on\":true,\"items\":{\"fps\":{\"on\":\"x\",\"x\":5,\"y\":-1},\"nada\":{\"on\":true}}},\"zoom\":{\"on\":false,\"factor\":\"muito\"}}");
        assertTrue(read.hud());
        assertFalse(read.zoom());
        assertEquals(4, read.zoomFactor());
        assertEquals(new Settings.Spot(true, 1, 0), read.items().get(HudItem.FPS));
        assertEquals(Settings.DEFAULT.items().get(HudItem.PING), read.items().get(HudItem.PING));
    }

    @Test
    void numbers_stay_in_range() {
        assertEquals(10, Settings.parse("{\"zoom\":{\"factor\":900}}").zoomFactor());
        assertEquals(4, Settings.parse("{\"zoom\":{\"factor\":NaN}}").zoomFactor());
        assertEquals(2, Settings.DEFAULT.withZoomFactor(0).zoomFactor());
    }
}
