package com.redescreen.mod.core;

import java.io.IOException;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

/** O arquivo das escolhas do jogador. Um que não dá para ler nunca é perdido: vai para uma cópia ao lado. */
public final class SettingsFile {

    private final Path file;

    public SettingsFile(Path file) {
        this.file = file;
    }

    /** Onde fica a cópia do que não deu para ler. */
    public Path kept() {
        return file.resolveSibling(file.getFileName() + ".bad");
    }

    /** O que está guardado, ou {@code null} se o arquivo está quebrado e agora também está em {@link #kept}. */
    public Settings read() throws IOException {
        if (!Files.exists(file)) return Settings.DEFAULT;

        String json = text();
        if (Settings.readable(json)) return Settings.parse(json);

        Files.copy(file, kept(), StandardCopyOption.REPLACE_EXISTING);

        return null;
    }

    /** Um editor antigo grava os acentos de outro jeito, e isso não estraga o resto. */
    private String text() throws IOException {
        try {
            return Files.readString(file, StandardCharsets.UTF_8);
        } catch (CharacterCodingException old) {
            return Files.readString(file, StandardCharsets.ISO_8859_1);
        }
    }

    /** Grava num temporário e troca, para um jogo fechado no meio não deixar meio arquivo. */
    public void write(Settings settings) throws IOException {
        Path temporary = file.resolveSibling(file.getFileName() + ".tmp");
        Files.createDirectories(file.getParent());
        Files.writeString(temporary, settings.toJson(), StandardCharsets.UTF_8);
        Files.move(temporary, file, StandardCopyOption.REPLACE_EXISTING);
    }
}
