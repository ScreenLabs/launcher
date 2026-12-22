package com.redescreen.mod.core;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * O que o mod lê do seu {@code screen.json}: para qual servidor o botão Jogar
 * leva e os atalhos da roda. Um arquivo quebrado nunca derruba o menu: cada campo ruim vira o padrão.
 */
public record ModConfig(String serverName, String serverAddress, List<Shortcut> shortcuts) {

    private static final List<Shortcut> DEFAULT_SHORTCUTS = List.of(
            new Shortcut("Spawn", "spawn"),
            new Shortcut("Home", "home"),
            new Shortcut("Loja", "loja"),
            new Shortcut("Kits", "kits"));

    public static final ModConfig DEFAULT = new ModConfig("Rede Screen", "redescreen.com");

    private static final int MAX_NAME = 32;

    private static final int MAX_ADDRESS = 255;

    private static final String DEFAULT_PORT = ":25565";

    private static final int MAX_SHORTCUTS = 8;

    private static final int MAX_LABEL = 16;

    private static final int MAX_COMMAND = 100;

    public ModConfig(String serverName, String serverAddress) {
        this(serverName, serverAddress, DEFAULT_SHORTCUTS);
    }

    public ModConfig withAddress(String address) {
        return new ModConfig(serverName, address, shortcuts);
    }

    /** {@code address} é este servidor, escrito com outra caixa, com a porta padrão ou com ponto no fim. */
    public boolean isServer(String address) {
        return address != null && normal(address).equals(normal(serverAddress));
    }

    private static String normal(String address) {
        String text = address.strip().toLowerCase(Locale.ROOT);
        if (text.endsWith(DEFAULT_PORT)) text = text.substring(0, text.length() - DEFAULT_PORT.length());
        if (text.endsWith(".")) text = text.substring(0, text.length() - 1);

        return text;
    }

    public static ModConfig parse(String json) {
        JsonObject root = root(json);
        JsonObject server = root.get("server") instanceof JsonObject object ? object : new JsonObject();
        String name = text(server.get("name"));
        String address = text(server.get("address"));

        return new ModConfig(
                goodName(name) ? cut(name.strip(), MAX_NAME) : DEFAULT.serverName,
                goodAddress(address) ? address : DEFAULT.serverAddress,
                root.get("shortcuts") instanceof JsonArray list ? shortcuts(list) : DEFAULT_SHORTCUTS);
    }

    /** Vazio no lugar do que não é um objeto. */
    private static JsonObject root(String json) {
        if (json == null) return new JsonObject();

        try {
            return JsonParser.parseString(json) instanceof JsonObject root ? root : new JsonObject();
        } catch (RuntimeException broken) {
            return new JsonObject();
        }
    }

    /** Um atalho ruim fica de fora sem levar os outros. */
    private static List<Shortcut> shortcuts(JsonArray list) {
        List<Shortcut> shortcuts = new ArrayList<>();
        for (JsonElement element : list) {
            if (shortcuts.size() == MAX_SHORTCUTS) break;
            if (!(element instanceof JsonObject json)) continue;

            String label = text(json.get("label"));
            String command = text(json.get("command"));
            if (!goodName(label) || command == null) continue;

            command = command.strip();
            if (command.startsWith("/")) command = command.substring(1).strip();
            if (command.isEmpty() || command.length() > MAX_COMMAND || command.chars().anyMatch(Character::isISOControl)) continue;

            shortcuts.add(new Shortcut(cut(label.strip(), MAX_LABEL), command));
        }

        return List.copyOf(shortcuts);
    }

    private static String text(JsonElement element) {
        if (element == null || !element.isJsonPrimitive() || !element.getAsJsonPrimitive().isString()) return null;

        return element.getAsString();
    }

    private static boolean goodName(String name) {
        return name != null && !name.isBlank();
    }

    private static boolean goodAddress(String address) {
        return address != null
                && !address.isEmpty()
                && address.length() <= MAX_ADDRESS
                && address.chars().noneMatch(c -> Character.isWhitespace(c) || Character.isISOControl(c));
    }

    private static String cut(String name, int max) {
        if (name.codePointCount(0, name.length()) <= max) return name;

        return name.substring(0, name.offsetByCodePoints(0, max));
    }
}
