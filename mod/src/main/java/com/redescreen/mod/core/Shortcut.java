package com.redescreen.mod.core;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;

/** Uma opção da roda de atalhos: o nome que aparece, o comando sem a barra e o item que a desenha, ou {@code null}. */
public record Shortcut(String label, String command, String icon) {

    /** Quantas opções cabem na roda. */
    public static final int MAX = 8;

    public static final int MAX_LABEL = 16;

    public static final int MAX_COMMAND = 100;

    private static final int MAX_ITEM = 64;

    private static final Pattern ITEM = Pattern.compile("[a-z0-9_.-]+:[a-z0-9_./-]+");

    /** A primeira palavra do comando, a que o servidor conhece. */
    public String name() {
        return command.split(" ", 2)[0];
    }

    /** Um atalho com o que foi digitado, ou {@code null} se não há um comando. Sem nome, ele ganha o do comando. */
    public static Shortcut of(String label, String command, String icon) {
        if (command == null) return null;

        String clean = command.strip();
        if (clean.startsWith("/")) clean = clean.substring(1).strip();
        if (clean.isEmpty() || clean.length() > MAX_COMMAND || clean.chars().anyMatch(Character::isISOControl)) return null;

        String shown = label == null || label.isBlank() ? named(clean.split(" ", 2)[0]) : label.strip();

        return new Shortcut(cut(shown, MAX_LABEL), clean, item(icon));
    }

    private static String named(String command) {
        int first = command.offsetByCodePoints(0, 1);

        return command.substring(0, first).toUpperCase(Locale.ROOT) + command.substring(first);
    }

    /**
     * O que guardar da roda que o jogador está montando: os atalhos {@code ready}, que já têm comando. Sem nenhum fica
     * {@code before}, a roda de quando ele começou. {@code null} é acompanhar a do servidor.
     */
    public static List<Shortcut> kept(List<Shortcut> ready, List<Shortcut> before, List<Shortcut> server) {
        List<Shortcut> kept = ready.isEmpty() ? before : ready;

        return server.equals(kept) ? null : kept;
    }

    /** Um atalho ruim fica de fora sem levar os outros. */
    public static List<Shortcut> read(JsonArray list) {
        List<Shortcut> shortcuts = new ArrayList<>();
        for (JsonElement element : list) {
            if (shortcuts.size() == MAX) break;
            if (!(element instanceof JsonObject json)) continue;

            String label = text(json.get("label"));
            if (label != null && label.isBlank()) continue;

            Shortcut shortcut = of(label, text(json.get("command")), text(json.get("icon")));
            if (shortcut != null) shortcuts.add(shortcut);
        }

        return List.copyOf(shortcuts);
    }

    public static JsonArray write(List<Shortcut> shortcuts) {
        JsonArray list = new JsonArray();
        for (Shortcut shortcut : shortcuts) {
            JsonObject json = new JsonObject();
            json.addProperty("label", shortcut.label);
            json.addProperty("command", shortcut.command);
            if (shortcut.icon != null) json.addProperty("icon", shortcut.icon);
            list.add(json);
        }

        return list;
    }

    /** O id de um item, com {@code minecraft:} quando falta, ou {@code null} se não é um. */
    private static String item(String id) {
        if (id == null) return null;

        String full = id.indexOf(':') < 0 ? "minecraft:" + id : id;

        return full.length() <= MAX_ITEM && ITEM.matcher(full).matches() ? full : null;
    }

    static String text(JsonElement element) {
        if (element == null || !element.isJsonPrimitive() || !element.getAsJsonPrimitive().isString()) return null;

        return element.getAsString();
    }

    /** Corta sem partir um emoji no meio. */
    static String cut(String name, int max) {
        if (name.codePointCount(0, name.length()) <= max) return name;

        return name.substring(0, name.offsetByCodePoints(0, max));
    }
}
