package com.redescreen.mod;

import com.mojang.blaze3d.platform.NativeImage;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.net.HelloPayload;
import com.redescreen.mod.net.UiPayload;
import java.util.List;
import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.networking.v1.C2SPlayChannelEvents;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Screenshot;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.PlayerFaceRenderer;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.client.resources.sounds.SoundInstance;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;
import net.minecraft.sounds.SoundEvent;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ResolvableProfile;

/** Integração com o cliente 1.21.11. */
public final class ClientApi {
    private ClientApi() {}

    public static Screen current(Minecraft client) {
        return client.screen;
    }

    public static void open(Minecraft client, Screen screen) {
        client.setScreen(screen);
    }

    public static boolean hasOverlay(Minecraft client) {
        return client.getOverlay() != null;
    }

    public static KeyEvent escape() {
        return new KeyEvent(com.mojang.blaze3d.platform.InputConstants.KEY_ESCAPE, 0, 0);
    }

    /** O servidor atual oferece este comando ao jogador. {@code name} é só a primeira palavra. */
    public static boolean knowsCommand(Minecraft client, String name) {
        ClientPacketListener connection = client.getConnection();

        return connection != null && connection.getCommands().getRoot().getChild(name) != null;
    }

    /** Cada trecho do texto com o estilo que ele tem na tela. */
    public static void visit(Component text, BiConsumer<Style, String> visitor) {
        text.visit((style, part) -> {
            visitor.accept(style, part);
            return Optional.empty();
        }, Style.EMPTY);
    }

    public static void registerKey(KeyMapping key) {
        KeyBindingHelper.registerKeyBinding(key);
    }

    /** Pinta sobre o jogo, embaixo do chat, a cada quadro. */
    public static void registerHud(Identifier id, Consumer<Frame> painter) {
        HudElementRegistry.attachElementBefore(VanillaHudElements.CHAT, id, (graphics, delta) -> painter.accept(new Frame(graphics)));
    }

    /** Os efeitos que o jogo desenha em cima à direita somem enquanto {@code replaced} for verdade. */
    public static void replaceEffects(BooleanSupplier replaced) {
        HudElementRegistry.replaceElement(VanillaHudElements.STATUS_EFFECTS, original -> (graphics, delta) -> {
            if (!replaced.getAsBoolean()) original.render(graphics, delta);
        });
    }

    /** A mira do jogo some enquanto {@code hidden} for verdade. */
    public static void hideCrosshair(BooleanSupplier hidden) {
        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, original -> (graphics, delta) -> {
            if (!hidden.getAsBoolean()) original.render(graphics, delta);
        });
    }

    /** Um item só para desenhar. */
    public static ItemStack icon(Item item) {
        return new ItemStack(item);
    }

    /** Os botões e textos de uma tela do jogo; o que entra nesta lista aparece nela. */
    public static List<AbstractWidget> widgets(Screen screen) {
        return Screens.getButtons(screen);
    }

    public static void show(AbstractWidget widget, boolean visible) {
        widget.visible = visible;
    }

    /** F1 apertado ou F3 aberto. Um item do F3 deixado "sempre visível" não conta como aberto. */
    public static boolean hudHidden(Minecraft client) {
        return client.options.hideGui || client.debugEntries.isOverlayVisible();
    }

    /** Um som da interface, sem posição no mundo. */
    public static SoundInstance sound(SoundEvent sound, float pitch, float volume) {
        return SimpleSoundInstance.forUI(sound, pitch, volume);
    }

    public static void capture(Minecraft client, Consumer<NativeImage> callback) {
        Screenshot.takeScreenshot(client.getMainRenderTarget(), callback);
    }

    public static void registerChannels(Runnable greet) {
        PayloadTypeRegistry.playC2S().register(HelloPayload.TYPE, HelloPayload.CODEC);
        PayloadTypeRegistry.playC2S().register(UiPayload.TYPE, UiPayload.CODEC);
        PayloadTypeRegistry.playS2C().register(UiPayload.TYPE, UiPayload.CODEC);
        C2SPlayChannelEvents.REGISTER.register((handler, sender, client, channels) -> {
            if (channels.contains(HelloPayload.ID)) client.execute(greet);
        });
    }

    public static void upload(Identifier id, String key, NativeImage image) {
        var manager = Minecraft.getInstance().getTextureManager();
        manager.register(id, new DynamicTexture(() -> "Screen " + key, image));
    }

    public abstract static class GameScreen extends Screen {
        protected GameScreen(Component title) { super(title); }

        @Override
        public final void render(GuiGraphics graphics, int x, int y, float tick) {
            paintScreen(new Frame(graphics), x, y, tick);
        }

        protected void paintScreen(Frame frame, int x, int y, float tick) {
            super.render(frame.raw, x, y, tick);
        }

        @Override
        public final void renderBackground(GuiGraphics graphics, int x, int y, float tick) {
            backdrop(new Frame(graphics));
        }

        protected void backdrop(Frame frame) {}
    }

    public abstract static class GameButton extends AbstractButton {
        protected GameButton(int x, int y, int w, int h, Component label) { super(x, y, w, h, label); }

        @Override
        protected final void renderContents(GuiGraphics graphics, int x, int y, float tick) {
            paintButton(new Frame(graphics));
        }

        protected abstract void paintButton(Frame frame);
    }

    public record Frame(GuiGraphics raw) {
        public void drawString(Font font, Component text, int x, int y, int color, boolean shadow) {
            raw.drawString(font, text, x, y, color, shadow);
        }

        public void blit(Textures.Entry texture, int x, int y, int w, int h, int color) {
            raw.blit(RenderPipelines.GUI_TEXTURED, texture.id(), x, y, 0f, 0f, w, h,
                    texture.width(), texture.height(), texture.width(), texture.height(), color);
        }

        public void face(Minecraft client, ResolvableProfile profile, int x, int y, int size) {
            PlayerFaceRenderer.draw(raw, client.playerSkinRenderCache().getOrDefault(profile).playerSkin(), x, y, size);
        }

        public void item(ItemStack stack, int x, int y) { raw.renderFakeItem(stack, x, y); }

        public void sprite(TextureAtlasSprite sprite, int x, int y, int size) {
            raw.blitSprite(RenderPipelines.GUI_TEXTURED, sprite, x, y, size, size);
        }
    }
}
