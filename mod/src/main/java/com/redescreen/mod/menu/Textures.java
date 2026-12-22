package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.mojang.blaze3d.platform.NativeImage;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Surface;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Supplier;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

/**
 * As imagens pintadas em Java, já como texturas do jogo. As pequenas (botões,
 * textos, logo) ficam numa lista limitada, a mais antiga sai primeiro. As
 * grandes (o fundo) têm um lugar com nome: pôr outra no lugar solta a anterior.
 * Só a thread do jogo usa esta classe.
 */
public final class Textures {

    /** {@code key} diz o que a imagem é (tamanho, escala, estado); {@code width} e {@code height} são em pixels da janela. */
    public record Entry(Identifier id, String key, int width, int height) {
    }

    private static final int LIMIT = 192;

    private final LinkedHashMap<String, Entry> small = new LinkedHashMap<>(32, 0.75f, true);

    private final Map<String, Entry> slots = new HashMap<>();

    /** De todas as telas juntas: com o mesmo nome, fechar uma soltaria a imagem da outra. */
    private static int serial;

    /** A imagem desta chave, pintada só na primeira vez. */
    public Entry get(String key, Supplier<Surface> painter) {
        Entry entry = small.get(key);
        if (entry != null) return entry;

        entry = upload(key, painter.get());
        small.put(key, entry);

        Iterator<Entry> oldest = small.values().iterator();
        while (small.size() > LIMIT && oldest.hasNext()) {
            release(oldest.next());
            oldest.remove();
        }

        return entry;
    }

    /** O que está no lugar {@code slot}, ou {@code null}. */
    public Entry slot(String slot) {
        return slots.get(slot);
    }

    /** Põe {@code surface} no lugar {@code slot} e solta o que estava lá. */
    public Entry put(String slot, String key, Surface surface) {
        Entry entry = upload(key, surface);
        Entry before = slots.put(slot, entry);
        if (before != null) release(before);

        return entry;
    }

    public void clear() {
        small.values().forEach(Textures::release);
        small.clear();
        slots.values().forEach(Textures::release);
        slots.clear();
    }

    /** Uma imagem dos recursos do jogo, para pintar com ela. */
    public static Surface read(Identifier id) {
        try (InputStream in = Minecraft.getInstance().getResourceManager().open(id); NativeImage image = NativeImage.read(in)) {
            return Surface.of(image.getWidth(), image.getHeight(), image.getPixels());
        } catch (IOException error) {
            throw new IllegalStateException("Falha ao carregar " + id, error);
        }
    }

    private Entry upload(String key, Surface surface) {
        NativeImage image = new NativeImage(surface.width, surface.height, false);
        int[] argb = surface.argb();

        for (int y = 0; y < surface.height; y++) {
            for (int x = 0; x < surface.width; x++) image.setPixel(x, y, argb[y * surface.width + x]);
        }

        Identifier id = Identifier.fromNamespaceAndPath(ScreenMod.ID, "dynamic/" + serial++);
        ClientApi.upload(id, key, image);

        return new Entry(id, key, surface.width, surface.height);
    }

    private static void release(Entry entry) {
        Minecraft.getInstance().getTextureManager().release(entry.id());
    }
}
