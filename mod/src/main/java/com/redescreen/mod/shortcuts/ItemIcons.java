package com.redescreen.mod.shortcuts;

import com.redescreen.mod.ClientApi;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

/** Os itens do jogo que servem de ícone para um atalho. */
public final class ItemIcons {

    /** Um item com o id e o nome dele no idioma do jogo. */
    public record Choice(String id, String name, ItemStack stack) {
    }

    /** Os que mais combinam com um comando de servidor vêm antes dos outros. */
    private static final List<String> FIRST = List.of(
            "compass", "red_bed", "emerald", "chest", "diamond_sword", "diamond_pickaxe", "ender_pearl", "ender_chest",
            "gold_ingot", "diamond", "nether_star", "tripwire_hook", "player_head", "name_tag", "writable_book", "enchanted_book",
            "shield", "bow", "netherite_chestplate", "golden_apple", "totem_of_undying", "elytra", "experience_bottle", "firework_rocket",
            "grass_block", "oak_door", "oak_sign", "spawner", "beacon", "anvil", "enchanting_table", "crafting_table",
            "wheat", "fishing_rod", "iron_pickaxe", "diamond_axe", "cake", "clock", "filled_map", "bell");

    private ItemIcons() {
    }

    /** O item que desenha um atalho, ou {@code null} se esta versão do jogo não tem um com esse nome. */
    public static ItemStack stack(String id) {
        Identifier parsed = id == null ? null : Identifier.tryParse(id);

        return parsed == null ? null : BuiltInRegistries.ITEM.getOptional(parsed).filter(item -> item != Items.AIR).map(ClientApi::icon).orElse(null);
    }

    public static List<Choice> all() {
        List<Choice> all = new ArrayList<>();
        for (Item item : BuiltInRegistries.ITEM) {
            if (item == Items.AIR) continue;

            all.add(new Choice(BuiltInRegistries.ITEM.getKey(item).toString(), Component.translatable(item.getDescriptionId()).getString(), ClientApi.icon(item)));
        }
        all.sort(Comparator.comparingInt(choice -> {
            int at = FIRST.indexOf(choice.id.substring(choice.id.indexOf(':') + 1));

            return at < 0 ? FIRST.size() : at;
        }));

        return all;
    }
}
