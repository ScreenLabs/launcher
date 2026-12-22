package com.redescreen.mod.core;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.Collections;
import java.util.EnumMap;
import java.util.Map;

/**
 * O que o jogador escolheu no painel do Péricles. Um arquivo quebrado ou editado
 * à mão nunca derruba o jogo: cada campo ruim vira o padrão, e número fora da
 * faixa vira o limite mais perto.
 */
public record Settings(
        boolean hud,
        Map<HudItem, Spot> items,
        boolean zoom,
        double zoomFactor,
        boolean mention,
        boolean mentionSound,
        boolean shortcuts) {

    public static final double MIN_ZOOM = 2;

    public static final double MAX_ZOOM = 10;

    private static final double DEFAULT_ZOOM = 4;

    public static final Settings DEFAULT = new Settings(false, Map.of(), true, DEFAULT_ZOOM, true, true, true);

    /** Se a peça aparece e onde, em frações do espaço livre. */
    public record Spot(boolean on, double x, double y) {

        public Spot {
            x = clamp(x, 0, 1, 0);
            y = clamp(y, 0, 1, 0);
        }

        public Spot withOn(boolean on) {
            return new Spot(on, x, y);
        }
    }

    /** Toda peça tem um lugar: a que faltar em {@code items} entra com o padrão. */
    public Settings {
        Map<HudItem, Spot> all = new EnumMap<>(HudItem.class);
        for (HudItem item : HudItem.values()) all.put(item, items.getOrDefault(item, defaultSpot(item)));

        items = Collections.unmodifiableMap(all);
        zoomFactor = clamp(zoomFactor, MIN_ZOOM, MAX_ZOOM, DEFAULT_ZOOM);
    }

    public static Spot defaultSpot(HudItem item) {
        return new Spot(item.onByDefault(), item.defaultX(), item.defaultY());
    }

    public Settings withHud(boolean hud) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withItem(HudItem item, Spot spot) {
        Map<HudItem, Spot> changed = new EnumMap<>(items);
        changed.put(item, spot);

        return new Settings(hud, changed, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withZoom(boolean zoom) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withZoomFactor(double zoomFactor) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withMention(boolean mention) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withMentionSound(boolean mentionSound) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public Settings withShortcuts(boolean shortcuts) {
        return new Settings(hud, items, zoom, zoomFactor, mention, mentionSound, shortcuts);
    }

    public static Settings parse(String json) {
        JsonObject root = object(json);
        JsonObject hud = child(root, "hud");
        JsonObject places = child(hud, "items");
        JsonObject zoom = child(root, "zoom");
        JsonObject mention = child(root, "mention");

        Map<HudItem, Spot> items = new EnumMap<>(HudItem.class);
        for (HudItem item : HudItem.values()) {
            JsonObject place = child(places, item.id());
            items.put(item, new Spot(
                    flag(place, "on", item.onByDefault()),
                    number(place, "x", item.defaultX()),
                    number(place, "y", item.defaultY())));
        }

        return new Settings(
                flag(hud, "on", DEFAULT.hud),
                items,
                flag(zoom, "on", DEFAULT.zoom),
                number(zoom, "factor", DEFAULT_ZOOM),
                flag(mention, "on", DEFAULT.mention),
                flag(mention, "sound", DEFAULT.mentionSound),
                flag(child(root, "shortcuts"), "on", DEFAULT.shortcuts));
    }

    public String toJson() {
        JsonObject places = new JsonObject();
        items.forEach((item, spot) -> {
            JsonObject place = new JsonObject();
            place.addProperty("on", spot.on);
            place.addProperty("x", spot.x);
            place.addProperty("y", spot.y);
            places.add(item.id(), place);
        });

        JsonObject hudJson = on(hud);
        hudJson.add("items", places);
        JsonObject zoomJson = on(zoom);
        zoomJson.addProperty("factor", zoomFactor);
        JsonObject mentionJson = on(mention);
        mentionJson.addProperty("sound", mentionSound);

        JsonObject root = new JsonObject();
        root.add("hud", hudJson);
        root.add("zoom", zoomJson);
        root.add("mention", mentionJson);
        root.add("shortcuts", on(shortcuts));

        return new GsonBuilder().setPrettyPrinting().create().toJson(root) + "\n";
    }

    private static JsonObject on(boolean on) {
        JsonObject json = new JsonObject();
        json.addProperty("on", on);

        return json;
    }

    /** Vazio no lugar do que não é um objeto, para quem lê não precisar perguntar. */
    private static JsonObject object(String json) {
        if (json == null) return new JsonObject();

        try {
            JsonElement root = JsonParser.parseString(json);

            return root.isJsonObject() ? root.getAsJsonObject() : new JsonObject();
        } catch (RuntimeException broken) {
            return new JsonObject();
        }
    }

    private static JsonObject child(JsonObject parent, String name) {
        JsonElement child = parent.get(name);

        return child != null && child.isJsonObject() ? child.getAsJsonObject() : new JsonObject();
    }

    private static boolean flag(JsonObject parent, String name, boolean fallback) {
        JsonElement value = parent.get(name);
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isBoolean()) return fallback;

        return value.getAsBoolean();
    }

    private static double number(JsonObject parent, String name, double fallback) {
        JsonElement value = parent.get(name);
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isNumber()) return fallback;

        double number = value.getAsDouble();

        return Double.isFinite(number) ? number : fallback;
    }

    private static double clamp(double value, double min, double max, double fallback) {
        if (!Double.isFinite(value)) return fallback;

        return Math.max(min, Math.min(max, value));
    }
}
