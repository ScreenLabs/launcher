package com.redescreen.mod.core;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.util.Collections;
import java.util.EnumMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * O que o jogador escolheu no painel do Péricles. Um arquivo quebrado ou editado
 * à mão nunca derruba o jogo: cada campo ruim vira o padrão, e número fora da
 * faixa vira o limite mais perto.
 *
 * @param looks     as cores que o jogador escolheu para cada peça do HUD
 * @param wheelSeen o jogador já usou a roda de atalhos, então não precisa mais da dica
 * @param wheel     os atalhos que o jogador montou, ou {@code null} para usar os do servidor
 */
public record Settings(
        boolean hud,
        Map<HudItem, Spot> items,
        Map<HudItem, Look> looks,
        boolean zoom,
        double zoomFactor,
        boolean mention,
        boolean mentionSound,
        boolean shortcuts,
        boolean wheelSeen,
        List<Shortcut> wheel) {

    /** Mais longe que qualquer tela; evita conta com número absurdo escrito à mão. */
    public static final int MAX_OFFSET = 10_000;

    public static final double MIN_ZOOM = 2;

    public static final double MAX_ZOOM = 10;

    private static final double DEFAULT_ZOOM = 4;

    /** Como a cor que se mexe vai para o arquivo. */
    private static final String RGB = "rgb";

    public static final Settings DEFAULT = new Settings(false, Map.of(), Map.of(), true, DEFAULT_ZOOM, true, true, true, false, null);

    /** De onde se mede a distância de uma peça: da esquerda ou do topo, do meio, da direita ou de baixo. */
    public enum Side {
        START, MIDDLE, END;

        String id() {
            return name().toLowerCase(Locale.ROOT);
        }
    }

    /** Se a peça aparece e a que distância, em pixels de GUI, de um lado da tela. */
    public record Spot(boolean on, Side h, int dx, Side v, int dy) {

        public Spot {
            dx = Math.clamp(dx, -MAX_OFFSET, MAX_OFFSET);
            dy = Math.clamp(dy, -MAX_OFFSET, MAX_OFFSET);
        }

        public Spot withOn(boolean on) {
            return new Spot(on, h, dx, v, dy);
        }
    }

    /** As cores de uma peça; {@code null} é a padrão, que muda junto com o mod, e {@link Rainbow#RGB} é a que se mexe. */
    public record Look(Integer main, Integer detail) {

        public static final Look PLAIN = new Look(null, null);

        public Look {
            main = clean(main);
            detail = clean(detail);
        }

        private static Integer clean(Integer color) {
            return color == null || color == Rainbow.RGB ? color : Integer.valueOf(Hex.opaque(color));
        }

        public Integer of(HudPart part) {
            return part == HudPart.MAIN ? main : detail;
        }

        public Look with(HudPart part, Integer color) {
            return part == HudPart.MAIN ? new Look(color, detail) : new Look(main, color);
        }
    }

    /** Toda peça tem um lugar e uma cara: a que faltar entra com o padrão. */
    public Settings {
        Map<HudItem, Spot> all = new EnumMap<>(HudItem.class);
        Map<HudItem, Look> painted = new EnumMap<>(HudItem.class);
        for (HudItem item : HudItem.values()) {
            all.put(item, items.getOrDefault(item, item.start()));
            painted.put(item, looks.getOrDefault(item, Look.PLAIN));
        }

        items = Collections.unmodifiableMap(all);
        looks = Collections.unmodifiableMap(painted);
        zoomFactor = clamp(zoomFactor, MIN_ZOOM, MAX_ZOOM, DEFAULT_ZOOM);
        wheel = wheel == null || wheel.isEmpty() ? null : List.copyOf(wheel);
    }

    public Settings withHud(boolean hud) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withItem(HudItem item, Spot spot) {
        Map<HudItem, Spot> changed = new EnumMap<>(items);
        changed.put(item, spot);

        return new Settings(hud, changed, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withLook(HudItem item, Look look) {
        Map<HudItem, Look> changed = new EnumMap<>(looks);
        changed.put(item, look);

        return new Settings(hud, items, changed, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    /** O lugar e as cores das peças como em {@code other}; o resto fica. */
    public Settings withPiecesOf(Settings other) {
        return new Settings(hud, other.items, other.looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    /** A cor escolhida, que pode ser {@link Rainbow#RGB}, ou, sem escolha, a padrão da peça. */
    public int color(HudItem item, HudPart part) {
        Integer chosen = looks.get(item).of(part);

        return chosen == null ? item.color(part) : chosen;
    }

    public Settings withZoom(boolean zoom) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withZoomFactor(double zoomFactor) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withMention(boolean mention) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withMentionSound(boolean mentionSound) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withShortcuts(boolean shortcuts) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public Settings withWheelSeen(boolean wheelSeen) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    /** {@code null} volta para os atalhos do servidor. */
    public Settings withWheel(List<Shortcut> wheel) {
        return new Settings(hud, items, looks, zoom, zoomFactor, mention, mentionSound, shortcuts, wheelSeen, wheel);
    }

    public List<Shortcut> wheelOr(List<Shortcut> server) {
        return wheel == null ? server : wheel;
    }

    /** {@code false} se o texto não é um objeto JSON, e {@link #parse} devolveria só o padrão. */
    public static boolean readable(String json) {
        try {
            return json != null && JsonParser.parseString(json).isJsonObject();
        } catch (RuntimeException broken) {
            return false;
        }
    }

    public static Settings parse(String json) {
        JsonObject root = object(json);
        JsonObject hud = child(root, "hud");
        JsonObject places = child(hud, "items");
        JsonObject zoom = child(root, "zoom");
        JsonObject mention = child(root, "mention");

        Map<HudItem, Spot> items = new EnumMap<>(HudItem.class);
        Map<HudItem, Look> looks = new EnumMap<>(HudItem.class);
        for (HudItem item : HudItem.values()) {
            JsonObject place = child(places, item.id());
            Spot start = item.start();
            items.put(item, new Spot(
                    flag(place, "on", start.on),
                    side(place, "h", start.h),
                    (int) number(place, "dx", start.dx),
                    side(place, "v", start.v),
                    (int) number(place, "dy", start.dy)));
            looks.put(item, new Look(color(place, HudPart.MAIN), color(place, HudPart.DETAIL)));
        }

        return new Settings(
                flag(hud, "on", DEFAULT.hud),
                items,
                looks,
                flag(zoom, "on", DEFAULT.zoom),
                number(zoom, "factor", DEFAULT_ZOOM),
                flag(mention, "on", DEFAULT.mention),
                flag(mention, "sound", DEFAULT.mentionSound),
                flag(child(root, "shortcuts"), "on", DEFAULT.shortcuts),
                flag(child(root, "shortcuts"), "seen", DEFAULT.wheelSeen),
                child(root, "shortcuts").get("list") instanceof JsonArray list ? Shortcut.read(list) : null);
    }

    public String toJson() {
        JsonObject places = new JsonObject();
        items.forEach((item, spot) -> {
            JsonObject place = new JsonObject();
            place.addProperty("on", spot.on);
            place.addProperty("h", spot.h.id());
            place.addProperty("dx", spot.dx);
            place.addProperty("v", spot.v.id());
            place.addProperty("dy", spot.dy);
            for (HudPart part : HudPart.values()) {
                Integer color = looks.get(item).of(part);
                if (color != null) place.addProperty(part.id(), color == Rainbow.RGB ? RGB : Hex.text(color));
            }
            places.add(item.id(), place);
        });

        JsonObject hudJson = on(hud);
        hudJson.add("items", places);
        JsonObject zoomJson = on(zoom);
        zoomJson.addProperty("factor", zoomFactor);
        JsonObject mentionJson = on(mention);
        mentionJson.addProperty("sound", mentionSound);

        JsonObject shortcutsJson = on(shortcuts);
        shortcutsJson.addProperty("seen", wheelSeen);
        if (wheel != null) shortcutsJson.add("list", Shortcut.write(wheel));

        JsonObject root = new JsonObject();
        root.add("hud", hudJson);
        root.add("zoom", zoomJson);
        root.add("mention", mentionJson);
        root.add("shortcuts", shortcutsJson);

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

    private static Integer color(JsonObject parent, HudPart part) {
        JsonElement value = parent.get(part.id());
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isString()) return null;

        return RGB.equalsIgnoreCase(value.getAsString()) ? Integer.valueOf(Rainbow.RGB) : Hex.parse(value.getAsString());
    }

    private static Side side(JsonObject parent, String name, Side fallback) {
        JsonElement value = parent.get(name);
        for (Side side : Side.values()) if (value != null && value.isJsonPrimitive() && side.id().equals(value.getAsString())) return side;

        return fallback;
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
