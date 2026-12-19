package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.mojang.blaze3d.platform.NativeImage;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.MenuLayout;
import com.redescreen.mod.core.ModConfig;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.ServerState;
import com.redescreen.mod.core.StatusText;
import com.redescreen.mod.core.Surface;
import java.io.IOException;
import java.io.InputStream;
import java.util.List;
import net.minecraft.SharedConstants;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.PlayerSkinWidget;
import net.minecraft.client.gui.components.Tooltip;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.CreditsAndAttributionScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.multiplayer.SafetyScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

/**
 * O menu principal do Screen. As posições vêm de {@link MenuLayout}, as formas
 * de {@link Chrome}; aqui fica só o que precisa do jogo. Qualquer erro em
 * {@code init}, {@code render} ou {@code tick} devolve o jogador ao menu do
 * jogo e o mod não tenta de novo até o jogo reiniciar.
 */
public final class ScreenMenu extends ClientApi.GameScreen {

    private static final Identifier LOGO = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/logo.png");

    /** Enquanto a janela muda de tamanho o fundo antigo é esticado; o novo só é pintado quando ela para. */
    private static final long REPAINT_DELAY_MS = 150;

    private static final int WHITE = 0xFFFFFFFF;

    private static final int SOFT_WHITE = 0xD9FFFFFF;

    /** Ficam entre uma visita e outra ao menu: voltar das opções não pinta tudo de novo. */
    private static final Textures TEXTURES = new Textures();

    private static final Identifier PORTAL = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/portal.png");
    private static Surface portalSource;
    private static Surface logoSource;

    private final ModConfig config = ScreenMod.config();

    private final ServerProbe probe = new ServerProbe(config);

    private MenuLayout layout;

    private MenuButton play;

    private int scale = 1;

    private long repaintAt;

    public ScreenMenu() {
        super(Component.translatable("narrator.screen.title"));
    }

    /** Solta as texturas do menu. Chamado ao entrar num mundo, na thread do jogo. */
    public static void releaseTextures() {
        TEXTURES.clear();
    }

    /** O status do servidor já tem resposta (ou desistência). */
    public boolean statusSettled() {
        return !(probe.state() instanceof ServerState.Checking);
    }

    Textures textures() {
        return TEXTURES;
    }

    int scale() {
        return scale;
    }

    Font font() {
        return font;
    }

    @Override
    protected void init() {
        if (!ScreenMod.GUARD.active()) return;

        try {
            build();
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("init", error);
        }
    }

    private void build() {
        if (ScreenMod.dev().breakMenu()) throw new IllegalStateException("SCREEN_MOD_BREAK=1");

        play = null;
        scale = Math.max(1, minecraft.getWindow().getGuiScale());
        layout = MenuLayout.compute(width, height);
        repaintAt = Util.getMillis() + REPAINT_DELAY_MS;

        Component blocked = multiplayerDisabledReason();
        Tooltip blockedTip = blocked == null ? null : Tooltip.create(blocked);

        play = new MenuButton(this, layout.play(), Component.literal("Jogar na Screen"), Chrome.Look.PLAY, this::play);
        play.active = blocked == null;
        play.setTooltip(blockedTip);
        addRenderableWidget(play);

        List<Rect> spots = layout.buttons();
        addRenderableWidget(quiet(spots.get(0), "menu.singleplayer", () -> ClientApi.open(minecraft, new SelectWorldScreen(this))));

        MenuButton multiplayer = quiet(spots.get(1), "menu.multiplayer", () -> ClientApi.open(minecraft,
                minecraft.options.skipMultiplayerWarning ? new JoinMultiplayerScreen(this) : new SafetyScreen(this)));
        multiplayer.active = blocked == null;
        multiplayer.setTooltip(blockedTip);
        addRenderableWidget(multiplayer);

        addRenderableWidget(quiet(spots.get(2), "menu.options", () -> ClientApi.open(minecraft, new OptionsScreen(this, minecraft.options))));
        addRenderableWidget(quiet(spots.get(3), "menu.quit", minecraft::stop));

        Rect skin = skinModel();
        if (skin != null) {
            var lookup = minecraft.getSkinManager().createLookup(minecraft.getGameProfile(), false);
            // Carrega a skin antes das letras para evitar cores trocadas no Vulkan.
            minecraft.getTextureManager().getTexture(lookup.get().body().texturePath());
            PlayerSkinWidget model = new PlayerSkinWidget(skin.w(), skin.h(), minecraft.getEntityModels(), lookup);
            model.setPosition(skin.x(), skin.y());
            addRenderableWidget(model);
        }

        // O aviso de copyright do jogo continua no menu, clicável como no original.
        Rect footer = layout.footer();
        Component copyright = copyright();
        int copyrightWidth = Math.min(font.width(copyright), footer.w());
        addRenderableWidget(new TextLink(this, new Rect(footer.right() - copyrightWidth, footer.y(), copyrightWidth, footer.h()), copyright,
                () -> ClientApi.open(minecraft, new CreditsAndAttributionScreen(this))));
    }

    private Component copyright() {
        return Component.translatable("title.credits").withStyle(Fonts.style(Fonts.Face.SMALL, scale));
    }

    /** Jogar começa com o foco: Enter num menu recém-aberto já entra no servidor. */
    @Override
    protected void setInitialFocus() {
        if (play != null && play.active) setInitialFocus(play);
    }

    /**
     * Um botão acende com o mouse em cima, ou com o foco quando o jogador está
     * no teclado. Jogar tem o foco desde o início, e sem essa regra ficaria
     * aceso o tempo todo para quem usa o mouse.
     */
    boolean lit(AbstractWidget widget) {
        return widget.isHovered() || widget.isFocused() && minecraft.getLastInputType().isKeyboard();
    }

    private MenuButton quiet(Rect rect, String key, Runnable action) {
        return new MenuButton(this, rect, Component.translatable(key), Chrome.Look.QUIET, action);
    }

    /** Onde o boneco cabe dentro do cartão da skin, ou {@code null} se o cartão não existe ou é baixo demais. */
    private Rect skinModel() {
        Rect card = layout.skin();
        if (card == null) return null;

        Rect model = new Rect(card.x() + 8, card.y() + 10, card.w() - 16, card.h() - 10 - NICK_BAND);

        return model.h() < 48 ? null : model;
    }

    /** A faixa de baixo do cartão da skin, onde vai o nick. */
    private static final int NICK_BAND = 26;

    /** A mesma regra do menu do jogo: conta sem multiplayer, nome banido ou banimento. */
    private Component multiplayerDisabledReason() {
        if (minecraft.allowsMultiplayer()) return null;
        if (minecraft.isNameBanned()) return Component.translatable("title.multiplayer.disabled.banned.name");

        var ban = minecraft.multiplayerBan();
        if (ban == null) return Component.translatable("title.multiplayer.disabled");

        return Component.translatable(ban.expires() != null
                ? "title.multiplayer.disabled.banned.temporary"
                : "title.multiplayer.disabled.banned.permanent");
    }

    private void play() {
        ServerData server = new ServerData(config.serverName(), config.serverAddress(), ServerData.Type.OTHER);
        server.setResourcePackStatus(ServerData.ServerPackStatus.ENABLED);

        ConnectScreen.startConnecting(this, minecraft, ServerAddress.parseString(config.serverAddress()), server, false, null);
    }

    @Override
    public void tick() {
        if (!ScreenMod.GUARD.active()) {
            ClientApi.open(minecraft, new TitleScreen());
            return;
        }

        try {
            probe.tick(Util.getMillis());
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("tick", error);
        }
    }

    @Override
    public void removed() {
        probe.stop();
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void backdrop(Frame graphics) {
        if (!ScreenMod.GUARD.active() || layout == null) {
            graphics.raw().fill(0, 0, width, height, 0xFF000000);
            return;
        }

        try {
            paint(graphics);
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("render", error);
        }
    }

    @Override
    public void paintScreen(Frame graphics, int mouseX, int mouseY, float partialTick) {
        if (!ScreenMod.GUARD.active()) return;

        try {
            super.paintScreen(graphics, mouseX, mouseY, partialTick);
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("render", error);
        }
    }

    private void paint(Frame graphics) {
        draw(graphics, background(), layout.screen());
        draw(graphics, logo(), layout.logo());

        ServerState state = probe.state();
        paintStatus(graphics, state);
        paintHero(graphics, state);
        paintSkinName(graphics);
        paintFooter(graphics);
    }

    private Textures.Entry background() {
        Rect screen = layout.screen();
        String key = screen.w() + "x" + screen.h() + "@" + scale;
        Textures.Entry current = TEXTURES.slot("background");

        if (current != null && (current.key().equals(key) || Util.getMillis() < repaintAt)) return current;

        if (portalSource == null) portalSource = readImage(PORTAL);
        return TEXTURES.put("background", key, Chrome.background(layout, scale, portalSource));
    }

    private Textures.Entry logo() {
        Rect logo = layout.logo();
        int fitting = Chrome.fittingScale(logo.w(), logo.h(), scale);

        return TEXTURES.get("logo/" + logo.w() + "x" + logo.h() + "@" + fitting,
                () -> logoSource().resized(logo.w() * fitting, logo.h() * fitting));
    }

    private Surface logoSource() {
        if (logoSource == null) logoSource = readImage(LOGO);
        return logoSource;
    }

    private Surface readImage(Identifier id) {

        try (InputStream in = minecraft.getResourceManager().open(id); NativeImage image = NativeImage.read(in)) {
            return Surface.of(image.getWidth(), image.getHeight(), image.getPixels());
        } catch (IOException error) {
            throw new IllegalStateException("Falha ao carregar " + id, error);
        }
    }

    private void paintStatus(Frame graphics, ServerState state) {
        Rect area = layout.status();
        int height = Math.min(area.h(), 16);
        int dot = 5;
        int pad = 7;
        int gap = 5;

        // Uma textura para todos os estados, carregada antes de medir os glifos.
        var pill = TEXTURES.get("pill/" + height + "@" + scale,
                () -> Chrome.button(150, height, scale, Chrome.Look.PILL, false));
        int color = StatusText.dot(state);
        var indicator = TEXTURES.get("dot/" + Integer.toHexString(color) + "@" + scale,
                () -> Chrome.dot(dot, scale, color));

        String text = fit(Fonts.Face.BODY, StatusText.pill(state, config.serverName()), area.w() - pad * 2 - dot - gap);
        int width = pad * 2 + dot + gap + width(Fonts.Face.BODY, text);
        int x = area.right() - width;
        int y = area.y() + (area.h() - height) / 2;

        draw(graphics, pill, new Rect(x, y, width, height));
        draw(graphics, indicator, new Rect(x + pad, y + (height - dot) / 2, dot, dot));

        text(graphics, Fonts.Face.BODY, text, x + pad + dot + gap, Fonts.centred(Fonts.Face.BODY, y, height), Paint.INK);
    }

    private void paintHero(Frame graphics, ServerState state) {
        Rect title = layout.title();
        String hello = fit(Fonts.Face.TITLE, "Olá, " + minecraft.getUser().getName() + "!", title.w());
        text(graphics, Fonts.Face.TITLE, hello, title.x(), Fonts.centred(Fonts.Face.TITLE, title.y(), title.h()), WHITE);

        Rect stats = layout.stats();
        int addressTop = title.bottom() + 5;
        if (addressTop + 8 <= stats.y() - 4) {
            String address = fit(Fonts.Face.BODY, config.serverAddress(), title.w());
            text(graphics, Fonts.Face.BODY, address, title.x(), Fonts.below(Fonts.Face.BODY, addressTop), SOFT_WHITE);
        }

        text(graphics, Fonts.Face.NUMBER, StatusText.players(state), stats.x(), Fonts.below(Fonts.Face.NUMBER, stats.y()), Paint.PRIMARY);
        text(graphics, Fonts.Face.SMALL, "jogando agora", stats.x(), Fonts.above(stats.bottom() - 1), SOFT_WHITE);
    }

    private void paintSkinName(Frame graphics) {
        Rect card = layout.skin();
        if (card == null) return;

        String nick = fit(Fonts.Face.BOLD, minecraft.getUser().getName(), card.w() - 16);
        int x = card.x() + (card.w() - width(Fonts.Face.BOLD, nick)) / 2;

        text(graphics, Fonts.Face.BOLD, nick, x, Fonts.centred(Fonts.Face.BOLD, card.bottom() - NICK_BAND, NICK_BAND), Paint.INK);
    }

    private void paintFooter(Frame graphics) {
        Rect footer = layout.footer();
        int room = footer.w() - font.width(copyright()) - 8;

        String versions = fit(Fonts.Face.SMALL, "Minecraft " + SharedConstants.getCurrentVersion().name() + " · Screen " + ScreenMod.version(), room);
        text(graphics, Fonts.Face.SMALL, versions, footer.x(), footer.y(), SOFT_WHITE);
    }

    private void draw(Frame graphics, Textures.Entry texture, Rect where) {
        graphics.blit(texture, where.x(), where.y(), where.w(), where.h(), 0xFFFFFFFF);
    }

    private void text(Frame graphics, Fonts.Face face, String text, int x, int y, int color) {
        if (text.isEmpty()) return;

        graphics.drawString(font, Fonts.text(face, scale, text), x, y, color, false);
    }

    private int width(Fonts.Face face, String text) {
        return Fonts.width(font, face, scale, text);
    }

    private String fit(Fonts.Face face, String text, int max) {
        return Ellipsis.fit(text, candidate -> width(face, candidate), Math.max(max, 0));
    }
}
