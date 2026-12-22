package com.redescreen.mod;

import com.redescreen.mod.core.Settings;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.function.UnaryOperator;
import net.fabricmc.loader.api.FabricLoader;

/** {@code config/pericles.json} da instância. Erro de disco vai para o log e o jogo segue com o que está na memória. */
final class SettingsStore {

    private final Path file = FabricLoader.getInstance().getConfigDir().resolve("pericles.json");

    private Settings settings = Settings.DEFAULT;

    private boolean dirty;

    void load() {
        if (!Files.exists(file)) return;

        try {
            settings = Settings.parse(Files.readString(file, StandardCharsets.UTF_8));
        } catch (IOException | RuntimeException error) {
            ScreenMod.LOGGER.warn("{} não foi lido; usando o padrão", file, error);
        }
    }

    Settings get() {
        return settings;
    }

    void change(UnaryOperator<Settings> change) {
        Settings changed = change.apply(settings);
        if (changed.equals(settings)) return;

        settings = changed;
        dirty = true;
    }

    /** Grava num temporário e troca, para um jogo fechado no meio não deixar meio arquivo. */
    void flush() {
        if (!dirty) return;

        dirty = false;
        Path temporary = file.resolveSibling(file.getFileName() + ".tmp");
        try {
            Files.createDirectories(file.getParent());
            Files.writeString(temporary, settings.toJson(), StandardCharsets.UTF_8);
            Files.move(temporary, file, StandardCopyOption.REPLACE_EXISTING);
        } catch (IOException error) {
            ScreenMod.LOGGER.warn("{} não foi gravado", file, error);
        }
    }
}
