package com.redescreen.mod;

import com.mojang.blaze3d.platform.NativeImage;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.net.HelloPayload;
import com.redescreen.mod.net.UiPayload;
import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.networking.v1.ServerboundPlayChannelEvents;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.components.PlayerFaceExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.core.Holder;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ResolvableProfile;

/** Integração com o cliente 26.4.x. */
public final class ClientApi {
    private ClientApi() {}

    public static Screen current(Minecraft client) {
        return client.gui.screen();
    }

    public static void open(Minecraft client, Screen screen) {
        client.gui.setScreen(screen);
    }

    public static boolean hasOverlay(Minecraft client) {
        return client.gui.overlay() != null;
    }

    public static KeyEvent escape() {
        return new KeyEvent(com.mojang.blaze3d.platform.InputConstants.KEY_ESCAPE, 0, 0, false);
    }

    /** O servidor atual oferece este comando ao jogador. {@code name} é só a primeira palavra. */
    public static boolean knowsCommand(Minecraft client, String name) {
        ClientPacketListener connection = client.getConnection();

        return connection != null && !connection.commandSuggestions().parse(name, connection.getSuggestionsProvider())
                .parseResults().getContext().getNodes().isEmpty();
    }

    /** Cada trecho do texto com o estilo que ele tem na tela. */
    public static void visit(Component text, BiConsumer<Style, String> visitor) {
        text.visitUnbounded((style, part) -> {
            visitor.accept(style, part);
            return Optional.empty();
        }, Style.EMPTY);
    }

    public static void registerKey(KeyMapping key) {
        KeyMappingHelper.registerKeyMapping(key);
    }

    /** Pinta sobre o jogo, embaixo do chat, a cada quadro. */
    public static void registerHud(Identifier id, Consumer<Frame> painter) {
        HudElementRegistry.attachElementBefore(VanillaHudElements.CHAT, id, graphics -> painter.accept(new Frame(graphics)));
    }

    /** F1 apertado ou F3 aberto. Um item do F3 deixado "sempre visível" não conta como aberto. */
    public static boolean hudHidden(Minecraft client) {
        return client.gui.hud.isHidden() || client.debugEntries.isOverlayVisible();
    }

    /** Um som da interface, sem posição no mundo. */
    public static SoundInstance sound(SoundEvent sound, float pitch, float volume) {
        return SimpleSoundInstance.forUI(Holder.direct(sound), pitch, volume);
    }

    public static void capture(Minecraft client, Consumer<NativeImage> callback) {
        Screenshot.takeScreenshot(client.gameRenderer.mainRenderTarget(), callback);
    }

    public static void registerChannels(Runnable greet) {
        PayloadTypeRegistry.serverboundPlay().register(HelloPayload.TYPE, HelloPayload.CODEC);
        PayloadTypeRegistry.serverboundPlay().register(UiPayload.TYPE, UiPayload.CODEC);
        PayloadTypeRegistry.clientboundPlay().register(UiPayload.TYPE, UiPayload.CODEC);
        ServerboundPlayChannelEvents.REGISTER.register((handler, sender, client, channels) -> {
            if (channels.contains(HelloPayload.ID)) client.execute(greet);
        });
    }

    public static void upload(Identifier id, String key, NativeImage image) {
        var manager = Minecraft.getInstance().getTextureManager();
        try (image) {
            var texture = TextureResources.from2dImage(() -> "Screen " + key, image);
            manager.registerProvider(id, new ExternalTextureProvider(texture));
        }
    }

    public abstract static class GameScreen extends Screen {
        protected GameScreen(Component title) { super(title); }

        @Override
        public final void extractRenderState(GuiGraphicsExtractor graphics) {
            paintScreen(new Frame(graphics), graphics.mouseX(), graphics.mouseY(), 0);
        }

        protected void paintScreen(Frame frame, int x, int y, float tick) {
            super.extractRenderState(frame.raw);
        }

        @Override
        public final void extractBackground(GuiGraphicsExtractor graphics) {
            backdrop(new Frame(graphics));
        }

        protected void backdrop(Frame frame) {}
    }

    public abstract static class GameButton extends AbstractButton {
        protected GameButton(int x, int y, int w, int h, Component label) { super(x, y, w, h, label); }

        @Override
        protected final void extractContents(GuiGraphicsExtractor graphics) {
            paintButton(new Frame(graphics));
        }

        protected abstract void paintButton(Frame frame);
    }

    public record Frame(GuiGraphicsExtractor raw) {
        public void drawString(Font font, Component text, int x, int y, int color, boolean shadow) {
            raw.text(font, text, x, y, color, shadow);
        }

        public void blit(Textures.Entry texture, int x, int y, int w, int h, int color) {
            raw.blit(GuiPipeline.TEXTURED, texture.id(), x, y, 0f, 0f, w, h,
                    texture.width(), texture.height(), texture.width(), texture.height(), color);
        }

        public void face(Minecraft client, ResolvableProfile profile, int x, int y, int size) {
            PlayerFaceExtractor.extractRenderState(raw, client.playerSkinRenderCache().getOrDefault(profile).playerSkin(), x, y, size);
        }

        public void item(ItemStack stack, int x, int y) { raw.fakeItem(stack, x, y); }

        public void sprite(TextureAtlasSprite sprite, int x, int y, int size) {
            raw.blitSprite(GuiPipeline.TEXTURED, sprite, x, y, size, size);
        }
    }
}
