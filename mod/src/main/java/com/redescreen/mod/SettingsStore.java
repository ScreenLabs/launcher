package com.redescreen.mod;

import com.redescreen.mod.core.Settings;
import com.redescreen.mod.core.SettingsFile;
import java.io.IOException;
import java.util.function.UnaryOperator;
import net.fabricmc.loader.api.FabricLoader;

/** {@code config/pericles.json} da instância. Erro de disco vai para o log e o jogo segue com o que está na memória. */
final class SettingsStore {

    private final SettingsFile file = new SettingsFile(FabricLoader.getInstance().getConfigDir().resolve("pericles.json"));

    private Settings settings = Settings.DEFAULT;

    private boolean dirty;

    void load() {
        try {
            Settings read = file.read();
            if (read != null) settings = read;
            else ScreenMod.LOGGER.warn("As escolhas do Péricles estão num arquivo quebrado; usando o padrão e guardando o que estava lá em {}", file.kept());
        } catch (IOException | RuntimeException error) {
            ScreenMod.LOGGER.warn("As escolhas do Péricles não foram lidas; usando o padrão", error);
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

    void flush() {
        if (!dirty) return;

        dirty = false;
        try {
            file.write(settings);
        } catch (IOException error) {
            ScreenMod.LOGGER.warn("As escolhas do Péricles não foram gravadas", error);
        }
    }
}
