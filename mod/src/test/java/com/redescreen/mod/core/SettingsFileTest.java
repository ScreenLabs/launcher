package com.redescreen.mod.core;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class SettingsFileTest {

    private static final Settings CUSTOM = Settings.DEFAULT.withWheel(List.of(new Shortcut("Início", "warp mina", null)));

    @TempDir
    Path folder;

    private Path path() {
        return folder.resolve("config").resolve("pericles.json");
    }

    private void put(String text, java.nio.charset.Charset charset) throws IOException {
        Files.createDirectories(path().getParent());
        Files.writeString(path(), text, charset);
    }

    @Test
    void what_is_written_is_read_back() throws IOException {
        SettingsFile file = new SettingsFile(path());
        assertEquals(Settings.DEFAULT, file.read(), "sem arquivo");
        file.write(CUSTOM);
        assertEquals(CUSTOM, file.read());
        assertFalse(Files.exists(file.kept()));
    }

    @Test
    void a_broken_file_is_kept_aside() throws IOException {
        String broken = CUSTOM.toJson().substring(0, 200);
        put(broken, StandardCharsets.UTF_8);
        SettingsFile file = new SettingsFile(path());
        assertNull(file.read());
        file.write(Settings.DEFAULT);
        assertEquals(broken, Files.readString(file.kept()));
    }

    @Test
    void a_file_saved_by_an_old_editor_is_still_read() throws IOException {
        put(CUSTOM.toJson(), StandardCharsets.ISO_8859_1);
        assertEquals(CUSTOM, new SettingsFile(path()).read());
    }
}
