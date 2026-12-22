package com.redescreen.mod.dev;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class DevOptionsTest {

    @Test
    void nothing_set_means_no_dev_behaviour() {
        DevOptions options = DevOptions.from(Map.of());
        assertNull(options.shot());
        assertNull(options.window());
        assertFalse(options.breakMenu());
        assertNull(options.server());
        assertEquals(List.of(), options.clicks());
    }

    @Test
    void reads_the_three_variables() {
        DevOptions options = DevOptions.from(Map.of("SCREEN_MOD_SHOT", "C:/tmp/a.png", "SCREEN_MOD_WINDOW", "1280x720@2", "SCREEN_MOD_BREAK", "1"));
        assertEquals("C:/tmp/a.png", options.shot());
        assertEquals(new DevOptions.Window(1280, 720, 2), options.window());
        assertTrue(options.breakMenu());
    }

    @Test
    void a_bad_window_is_ignored() {
        for (String bad : List.of("", "1280x720", "axb@2", "1280x720@0", "10x10@1", "99999x720@2", "1280x720@9"))
            assertNull(DevOptions.parseWindow(bad), bad);
    }

    @Test
    void a_blank_shot_path_and_other_break_values_are_off() {
        DevOptions options = DevOptions.from(Map.of("SCREEN_MOD_SHOT", "  ", "SCREEN_MOD_BREAK", "0"));
        assertNull(options.shot());
        assertFalse(options.breakMenu());
    }

    @Test
    void reads_the_test_server_and_the_clicks() {
        DevOptions options = DevOptions.from(Map.of("SCREEN_MOD_SERVER", " 127.0.0.1:1 ", "SCREEN_MOD_CLICK", "120,200; 300,40"));
        assertEquals("127.0.0.1:1", options.server());
        assertEquals(List.of(new DevOptions.Click(120, 200), new DevOptions.Click(300, 40)), options.clicks());
    }

    @Test
    void one_bad_click_throws_the_whole_list_away() {
        for (String bad : List.of("", "120", "120,200;abc", "120,200;;", "-1,5", "120,99999"))
            assertEquals(List.of(), DevOptions.parseClicks(bad), bad);
    }

    @Test
    void a_blank_test_server_is_no_test_server() {
        assertNull(DevOptions.from(Map.of("SCREEN_MOD_SERVER", " ")).server());
    }

    @Test
    void reads_the_pretend_return_from_the_server() {
        assertTrue(DevOptions.from(Map.of("SCREEN_MOD_RETURNING", "1")).returning());
        assertFalse(DevOptions.from(Map.of()).returning());
    }

    @Test
    void reads_the_screen_preview_file() {
        assertEquals("C:/tmp/kit.bin", DevOptions.from(Map.of("SCREEN_MOD_PREVIEW", " C:/tmp/kit.bin ")).preview());
        assertNull(DevOptions.from(Map.of("SCREEN_MOD_PREVIEW", " ")).preview());
        assertNull(DevOptions.from(Map.of()).preview());
    }

    @Test
    void reads_how_far_to_scroll_the_preview() {
        assertEquals(120, DevOptions.from(Map.of("SCREEN_MOD_SCROLL", " 120 ")).scroll());
        assertEquals(0, DevOptions.from(Map.of("SCREEN_MOD_SCROLL", "-5")).scroll());
        assertEquals(0, DevOptions.from(Map.of("SCREEN_MOD_SCROLL", "muito")).scroll());
        assertEquals(0, DevOptions.from(Map.of()).scroll());
    }

    @Test
    void reads_where_to_pretend_the_mouse_is() {
        assertEquals(new DevOptions.Click(292, 283), DevOptions.from(Map.of("SCREEN_MOD_HOVER", "292,283")).hover());
        assertNull(DevOptions.from(Map.of("SCREEN_MOD_HOVER", "292")).hover());
        assertNull(DevOptions.from(Map.of("SCREEN_MOD_HOVER", "1,2;3,4")).hover());
        assertNull(DevOptions.from(Map.of()).hover());
    }

    @Test
    void reads_the_steps_to_run_on_the_preview() {
        assertEquals(List.of("cover", "back", "esc", "replace"), DevOptions.from(Map.of("SCREEN_MOD_ACT", " cover, BACK ,esc,replace")).acts());
        assertEquals(List.of(), DevOptions.from(Map.of("SCREEN_MOD_ACT", "esc,pular")).acts());
        assertEquals(List.of(), DevOptions.from(Map.of("SCREEN_MOD_ACT", " ")).acts());
        assertEquals(List.of(), DevOptions.from(Map.of()).acts());
    }

    @Test
    void only_known_screens_can_be_opened() {
        assertEquals("panel", DevOptions.parseOpen("panel"));
        assertEquals("hud", DevOptions.parseOpen(" HUD "));
        for (String bad : new String[] { null, "", "x" }) assertNull(DevOptions.parseOpen(bad), bad);
        assertEquals("panel", DevOptions.from(Map.of("SCREEN_MOD_OPEN", "panel")).open());
    }
}
