package com.redescreen.mod.ui;

import com.google.common.collect.ImmutableMultimap;
import com.mojang.authlib.GameProfile;
import com.mojang.authlib.properties.Property;
import com.mojang.authlib.properties.PropertyMap;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.proto.UiOpen;
import com.redescreen.mod.core.proto.UiOpen.Op;
import com.redescreen.mod.core.ui.PackShader;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.PlayerFaceRenderer;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ResolvableProfile;

/**
 * Pinta as ordens de uma tela do servidor. Tudo que dá para resolver uma vez (fontes, perfis,
 * itens) é resolvido ao receber a tela, não a cada quadro.
 */
final class OpPainter {

    /** Nenhuma peça de arte do pack é mais alta que isto; serve só para pular o que está fora da vista. */
    private static final int MAX_GLYPH_HEIGHT = 256;

    private static final int ITEM_SIZE = 16;

    private static final int SPRITE_SIZE = 8;

    private interface Step {
        /** Faixa vertical ocupada, em coordenadas da tela. */
        int top();

        int bottom();

        void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top);
    }

    private final List<Step> steps;

    OpPainter(UiOpen open, FontDescription[] fonts) {
        List<Step> steps = new ArrayList<>(open.ops().size());
        int skipped = 0;
        for (Op op : open.ops()) {
            if (op instanceof UiOpen.Glyphs glyphs && glyphs.text().isEmpty()) continue;

            Step step = prepare(op, fonts);
            if (step == null) skipped++;
            else steps.add(step);
        }
        if (skipped > 0) {
            ScreenMod.LOGGER.warn("Tela do servidor: {} peças não puderam ser pintadas e foram puladas", skipped);
        }
        this.steps = steps;
    }

    /** Pinta o que cruza a faixa {@code viewTop..viewBottom} (coordenadas da tela). */
    void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top, int viewTop, int viewBottom) {
        for (Step step : steps) {
            if (step.bottom() <= viewTop || step.top() >= viewBottom) continue;

            step.paint(graphics, minecraft, left, top);
        }
    }

    private static Step prepare(Op op, FontDescription[] fonts) {
        return switch (op) {
            case UiOpen.Glyphs glyphs -> glyphs(glyphs.x(), glyphs.y(), fonts[glyphs.font()], glyphs.text(), glyphs.color(), glyphs.bold(), glyphs.shadow());
            case UiOpen.Fill fill -> fill(fill);
            case UiOpen.Head head -> head(head);
            case UiOpen.Item item -> item(item, fonts);
            case UiOpen.Sprite sprite -> sprite(sprite);
        };
    }

    private static Step glyphs(int x, int y, FontDescription font, String text, int color, boolean bold, boolean shadow) {
        if (font == null) return null;

        Style style = Style.EMPTY.withFont(font);
        Component component = Component.literal(text).withStyle(bold ? style.withBold(true) : style);

        return new Step() {
            @Override
            public int top() {
                return y;
            }

            @Override
            public int bottom() {
                return y + MAX_GLYPH_HEIGHT;
            }

            @Override
            public void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top) {
                Font renderer = minecraft.font;

                graphics.drawString(renderer, component, left + x, top + y, color, shadow);
            }
        };
    }

    private static Step fill(UiOpen.Fill fill) {
        int color = PackShader.safeFill(fill.color());

        return new Step() {
            @Override
            public int top() {
                return fill.y();
            }

            @Override
            public int bottom() {
                return fill.y() + fill.h();
            }

            @Override
            public void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top) {
                graphics.fill(left + fill.x(), top + fill.y(), left + fill.x() + fill.w(), top + fill.y() + fill.h(), color);
            }
        };
    }

    private static Step head(UiOpen.Head head) {
        ResolvableProfile profile = profile(head);

        return new Step() {
            @Override
            public int top() {
                return head.y();
            }

            @Override
            public int bottom() {
                return head.y() + head.size();
            }

            @Override
            public void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top) {
                PlayerFaceRenderer.draw(graphics, minecraft.playerSkinRenderCache().getOrDefault(profile).playerSkin(), left + head.x(), top + head.y(), head.size());
            }
        };
    }

    /**
     * Com a skin na mensagem, o perfil já vem pronto e nada é buscado. Só com id ou nome, o jogo
     * busca a skin como faz com qualquer cabeça de jogador num texto.
     */
    private static ResolvableProfile profile(UiOpen.Head head) {
        String name = head.name() != null && !head.name().isEmpty() && head.name().length() <= 16 ? head.name() : null;

        if (head.skin() != null) {
            Property textures = head.signature() == null
                    ? new Property("textures", head.skin())
                    : new Property("textures", head.skin(), head.signature());
            return ResolvableProfile.createResolved(new GameProfile(
                    head.id() == null ? Util.NIL_UUID : head.id(),
                    name == null ? "" : name,
                    new PropertyMap(ImmutableMultimap.of("textures", textures))));
        }
        if (head.id() != null) return ResolvableProfile.createUnresolved(head.id());
        if (name != null) return ResolvableProfile.createUnresolved(name);

        return ResolvableProfile.createResolved(new GameProfile(Util.NIL_UUID, ""));
    }

    /**
     * O item de verdade quando o cliente conhece o id e não há modelo nem tinta do pack; senão o
     * glyph de reserva que o pack tem para ele; sem reserva, o item de verdade mesmo assim.
     */
    private static Step item(UiOpen.Item item, FontDescription[] fonts) {
        ItemStack stack = stack(item);
        boolean plain = item.model() == null && item.tint() == null;

        if (stack != null && (plain || item.fallback() == null)) {
            return new Step() {
                @Override
                public int top() {
                    return item.y();
                }

                @Override
                public int bottom() {
                    return item.y() + ITEM_SIZE;
                }

                @Override
                public void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top) {
                    graphics.renderFakeItem(stack, left + item.x(), top + item.y());
                }
            };
        }
        if (item.fallback() == null) return null;

        return glyphs(item.x(), item.y(), fonts[item.fallback().font()], item.fallback().text(), item.fallback().color(), false, false);
    }

    private static ItemStack stack(UiOpen.Item item) {
        Identifier id = Identifier.tryParse(item.id());
        if (id == null) return null;

        return BuiltInRegistries.ITEM.getOptional(id).map(found -> {
            ItemStack stack = new ItemStack(found);
            Identifier model = item.model() == null ? null : Identifier.tryParse(item.model());

            if (model != null) stack.set(DataComponents.ITEM_MODEL, model);
            if (item.glint()) stack.set(DataComponents.ENCHANTMENT_GLINT_OVERRIDE, true);

            return stack;
        }).orElse(null);
    }

    private static Step sprite(UiOpen.Sprite sprite) {
        Identifier atlas = Identifier.tryParse(sprite.atlas());
        Identifier id = Identifier.tryParse(sprite.sprite());
        if (atlas == null || id == null) return null;

        return new Step() {
            private boolean missing;

            @Override
            public int top() {
                return sprite.y();
            }

            @Override
            public int bottom() {
                return sprite.y() + SPRITE_SIZE;
            }

            @Override
            public void paint(GuiGraphics graphics, Minecraft minecraft, int left, int top) {
                if (missing) return;

                TextureAtlasSprite found;
                try {
                    found = minecraft.getAtlasManager().getAtlasOrThrow(atlas).getSprite(id);
                } catch (IllegalArgumentException error) {
                    missing = true;
                    ScreenMod.LOGGER.warn("Tela do servidor: atlas {} não existe neste cliente", atlas);
                    return;
                }

                graphics.blitSprite(RenderPipelines.GUI_TEXTURED, found, left + sprite.x(), top + sprite.y(), SPRITE_SIZE, SPRITE_SIZE);
            }
        };
    }
}
