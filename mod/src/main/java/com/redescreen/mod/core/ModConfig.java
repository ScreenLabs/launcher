package com.redescreen.mod.core;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.Locale;

/**
 * O que o mod lê do seu {@code screen.json}: para qual servidor o botão Jogar
 * leva. Um arquivo quebrado nunca derruba o menu: cada campo ruim vira o padrão.
 */
public record ModConfig(String serverName, String serverAddress) {

    public static final ModConfig DEFAULT = new ModConfig("Rede Screen", "redescreen.com");

    private static final int MAX_NAME = 32;

    private static final int MAX_ADDRESS = 255;

    private static final String DEFAULT_PORT = ":25565";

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
        JsonObject server = server(json);
        if (server == null) return DEFAULT;

        String name = text(server.get("name"));
        String address = text(server.get("address"));

        return new ModConfig(goodName(name) ? cut(name.strip()) : DEFAULT.serverName, goodAddress(address) ? address : DEFAULT.serverAddress);
    }

    private static JsonObject server(String json) {
        if (json == null) return null;

        try {
            JsonElement root = JsonParser.parseString(json);
            if (!root.isJsonObject()) return null;

            JsonElement server = root.getAsJsonObject().get("server");

            return server != null && server.isJsonObject() ? server.getAsJsonObject() : null;
        } catch (RuntimeException broken) {
            return null;
        }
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

    private static String cut(String name) {
        if (name.codePointCount(0, name.length()) <= MAX_NAME) return name;

        return name.substring(0, name.offsetByCodePoints(0, MAX_NAME));
    }
}
