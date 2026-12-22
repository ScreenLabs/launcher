package com.redescreen.mod.menu;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Icon;
import com.redescreen.mod.core.MenuLayout;
import com.redescreen.mod.core.ModConfig;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Scene;
import com.redescreen.mod.core.ServerState;
import com.redescreen.mod.core.StatusText;
import com.redescreen.mod.core.Surface;
import com.redescreen.mod.panel.PericlesPanel;
import java.util.Iterator;
import java.util.concurrent.CompletableFuture;
import java.util.function.Supplier;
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
import net.minecraft.client.multiplayer.ServerList;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

/**
 * O menu principal do Screen. As posições vêm de {@link MenuLayout}, o fundo de
 * {@link Scene} e as formas de {@link Chrome}; aqui fica só o que precisa do jogo. Qualquer erro em
 * {@code init}, {@code render} ou {@code tick} devolve o jogador ao menu do
 * jogo e o mod não tenta de novo até o jogo reiniciar.
 */
public final class ScreenMenu extends ClientApi.GameScreen implements ButtonHost {

    private static final Identifier LOGO = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/logo.png");

    /** Enquanto a janela muda de tamanho o fundo antigo é esticado; o novo só é pintado quando ela para. */
    private static final long REPAINT_DELAY_MS = 150;

    /** Ficam entre uma visita e outra ao menu: voltar das opções não pinta tudo de novo. */
    private static final Textures TEXTURES = new Textures();

    private static final Identifier PORTAL = Identifier.fromNamespaceAndPath(ScreenMod.ID, "textures/gui/portal.png");

    private static final Identifier GRASS_TOP = Identifier.withDefaultNamespace("textures/block/grass_block_top.png");

    private static final Identifier GRASS_SIDE = Identifier.withDefaultNamespace("textures/block/grass_block_side.png");

    private static final Identifier DIRT = Identifier.withDefaultNamespace("textures/block/dirt.png");

    /** As brasas que sobem do chão. */
    private static final int EMBERS = 14;

    /** O fundo que está sendo pintado, ou {@code null}. */
    private record Painting(String key, CompletableFuture<Surface> scene) {
    }

    private static Painting painting;

    private static Surface portalSource;

    private static Surface logoSource;

    /** O Péricles cumprimenta só na primeira vez que o menu aparece. */
    private static boolean greeted;

    private final ModConfig config = ScreenMod.config();

    private final ServerProbe probe = new ServerProbe(config);

    private MenuLayout layout;

    private MenuButton play;

    private MenuButton panel;

    private SlimeWidget slime;

    /** O botão que o Péricles acabou de comentar. */
    private AbstractWidget spokenOf;

    private int scale = 1;

    private long repaintAt;

    public ScreenMenu() {
        super(Component.translatable("narrator.screen.title"));
    }

    /** Solta as texturas do menu. Chamado ao entrar num mundo, na thread do jogo. */
    public static void releaseTextures() {
        painting = null;
        TEXTURES.clear();
    }

    /** O status do servidor já tem resposta (ou desistência) e o fundo de verdade está pronto. */
    public boolean settled() {
        return !(probe.state() instanceof ServerState.Checking) && painting == null;
    }

    @Override
    public Textures textures() {
        return TEXTURES;
    }

    @Override
    public int scale() {
        return scale;
    }

    @Override
    public Font font() {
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
        panel = null;
        slime = null;
        scale = Math.max(1, minecraft.getWindow().getGuiScale());
        layout = MenuLayout.compute(width, height);
        repaintAt = Util.getMillis() + REPAINT_DELAY_MS;

        Component blocked = multiplayerDisabledReason();
        Tooltip blockedTip = blocked == null ? null : Tooltip.create(blocked);

        play = MenuButton.big(this, layout.play(), Component.literal("Jogar no Screen"), Icon.SWORD, this::invitation, this::play);
        play.active = blocked == null;
        play.setTooltip(blockedTip);
        addRenderableWidget(play);

        Iterator<Rect> rows = layout.rows().iterator();
        addRenderableWidget(row(rows.next(), Component.translatable("menu.singleplayer"), Icon.WORLD,
                () -> ClientApi.open(minecraft, new SelectWorldScreen(this))));

        MenuButton multiplayer = row(rows.next(), Component.translatable("menu.multiplayer"), Icon.GLOBE, () -> ClientApi.open(minecraft,
                minecraft.options.skipMultiplayerWarning ? new JoinMultiplayerScreen(this) : new SafetyScreen(this)));
        multiplayer.active = blocked == null;
        multiplayer.setTooltip(blockedTip);
        addRenderableWidget(multiplayer);

        if (ScreenMod.GUARDS.active(Feature.PANEL)) {
            panel = row(rows.next(), Component.literal("Péricles, o mod"), Icon.SLIME, () -> ClientApi.open(minecraft, new PericlesPanel(this)));
            addRenderableWidget(panel);
        }
        addRenderableWidget(row(rows.next(), Component.translatable("menu.options"), Icon.GEAR,
                () -> ClientApi.open(minecraft, new OptionsScreen(this, minecraft.options))));
        addRenderableWidget(row(rows.next(), Component.translatable("menu.quit"), Icon.DOOR, minecraft::stop));

        Rect skin = layout.skin();
        if (skin != null) {
            var lookup = minecraft.getSkinManager().createLookup(minecraft.getGameProfile(), false);
            // Carrega a skin antes das letras para evitar cores trocadas no Vulkan.
            minecraft.getTextureManager().getTexture(lookup.get().body().texturePath());
            PlayerSkinWidget model = new PlayerSkinWidget(skin.w(), skin.h(), minecraft.getEntityModels(), lookup);
            // O jogo deixa um respiro embaixo dos pés; sem ele o boneco pisa no chão.
            model.setPosition(skin.x(), skin.y() + skin.h() / 22);
            addRenderableWidget(model);
        }

        ScreenMod.guarded(Feature.SLIME, "montar", () -> {
            int right = skin == null ? width - 6 : skin.x() + skin.w() / 5 - 5;
            int left = Math.max(layout.play().right() + 6, right - layout.bubbleRoom());

            slime = new SlimeWidget(this, layout.slime(), new Rect(left, 0, right - left, height), () -> play.active && lit(play));
            if (!greeted) slime.say("E aí, " + minecraft.getUser().getName() + "?");
            greeted = true;
            addRenderableWidget(slime);
        });

        // O aviso de copyright do jogo continua no menu, clicável como no original.
        Rect footer = layout.footer();
        Component copyright = copyright();
        int copyrightWidth = Math.min(width(Fonts.Face.SMALL, copyright.getString()), footer.w());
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

    @Override
    public boolean lit(AbstractWidget widget) {
        return widget.isHovered() || widget.isFocused() && minecraft.getLastInputType().isKeyboard();
    }

    private MenuButton row(Rect rect, Component label, Icon icon, Runnable action) {
        return new MenuButton(this, rect, label, Chrome.Look.ROW, icon, action);
    }

    /** A segunda linha do Jogar: quanta gente está lá, ou o endereço enquanto não se sabe. */
    private String invitation() {
        String count = StatusText.players(probe.state());

        return count.isEmpty() ? config.serverAddress() : count;
    }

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
        ServerData server = server();

        ConnectScreen.startConnecting(this, minecraft, ServerAddress.parseString(config.serverAddress()), server, false, null);
    }

    /**
     * O Screen da lista de servidores do jogador, para entrar por aqui ser igual
     * a entrar por lá: o que ele já aceitou ou recusou no servidor continua valendo.
     */
    private ServerData server() {
        ServerList list = new ServerList(minecraft);
        list.load();

        ServerData saved = list.get(config.serverAddress());
        if (saved != null && saved.getResourcePackStatus() != ServerData.ServerPackStatus.PROMPT) return saved;

        ServerData server = saved != null ? saved : new ServerData(config.serverName(), config.serverAddress(), ServerData.Type.OTHER);
        server.setResourcePackStatus(ServerData.ServerPackStatus.ENABLED);

        return server;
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
            introduce();
            super.paintScreen(graphics, mouseX, mouseY, partialTick);
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("render", error);
        }
    }

    private void paint(Frame graphics) {
        draw(graphics, background(), layout.screen());
        draw(graphics, logo(), layout.logo());

        paintEmbers(graphics);
        paintNameTag(graphics);
        paintFooter(graphics);
    }

    /** Quem passa pela linha do mod ouve do próprio Péricles o que tem lá. */
    private void introduce() {
        AbstractWidget now = panel != null && lit(panel) ? panel : null;
        if (now != null && now != spokenOf && slime != null) slime.say("HUD, zoom e atalhos: é comigo!");
        spokenOf = now;
    }

    /** O que as outras telas do Péricles mostram atrás delas fora de um mundo: o último cenário do menu. */
    public static boolean paintScenery(Frame graphics, int width, int height) {
        if (painting != null && !painting.scene.isCompletedExceptionally()) collect();
        Textures.Entry scenery = TEXTURES.slot("background");
        if (scenery == null) return false;

        graphics.blit(scenery, 0, 0, width, height, 0xFFFFFFFF);

        return true;
    }

    /** O portal do Screen, para pintar com ele. */
    public static Surface portal() {
        if (portalSource == null) portalSource = Textures.read(PORTAL);

        return portalSource;
    }

    private void paintEmbers(Frame graphics) {
        long now = Util.getMillis();
        int from = layout.play().right();
        int ground = layout.ground().y() + layout.pixel() * 2;

        for (int i = 0; i < EMBERS; i++) {
            long life = 5000 + i * 731 % 4000;
            double share = Math.floorMod(now + i * 1777L, life) / (double) life;
            int x = from + Math.floorMod(i * 7919 + 131, Math.max(1, width - from)) + (int) (6 * Math.sin(share * 9 + i));
            int y = ground - (int) (share * height * (0.35 + i % 5 * 0.1));
            int alpha = (int) (200 * Math.sin(Math.PI * share));
            int side = i % 3 == 0 ? layout.pixel() : 1;

            graphics.raw().fill(x, y, x + side, y + side, alpha << 24 | (i % 2 == 0 ? 0xFFB63F : 0xFF7A1C));
        }
    }

    /** O nome em cima da cabeça, como o jogo mostra os outros jogadores. */
    private void paintNameTag(Frame graphics) {
        Rect skin = layout.skin();
        if (skin == null) return;

        Component name = Component.literal(minecraft.getUser().getName());
        int wide = font.width(name);
        int x = Math.min(skin.x() + (skin.w() - wide) / 2, width - wide - 6);
        int y = skin.y() - 8;

        graphics.raw().fill(x - 2, y - 2, x + wide + 1, y + 9, 0x66000000);
        graphics.drawString(font, name, x, y, Paint.INK, false);
    }

    private Textures.Entry background() {
        Rect screen = layout.screen();
        String size = screen.w() + "x" + screen.h() + "@";
        String key = size + scale;
        Textures.Entry current = TEXTURES.slot("background");
        if (current != null && current.key().equals(key)) {
            painting = null;
            return current;
        }

        // O primeiro sai na hora, em baixa resolução; o de verdade custa vários quadros e é pintado fora da thread do jogo.
        boolean first = current == null;
        if (first) current = TEXTURES.put("background", size + 1, scene(1).get());
        if (painting != null && painting.key.equals(key)) return collect() ? TEXTURES.slot("background") : current;
        if (scale > 1 && (first || Util.getMillis() >= repaintAt)) painting = new Painting(key, CompletableFuture.supplyAsync(scene(scale)));
        else if (scale == 1 && !first && Util.getMillis() >= repaintAt) current = TEXTURES.put("background", key, scene(1).get());

        return current;
    }

    /** Troca o fundo provisório pelo de verdade, se ele já está pronto. */
    private static boolean collect() {
        if (painting == null || !painting.scene.isDone()) return false;

        Painting done = painting;
        painting = null;
        TEXTURES.put("background", done.key, done.scene.join());

        return true;
    }

    /** Lê o que precisa agora e pinta quando pedirem. */
    private Supplier<Surface> scene(int scale) {
        MenuLayout layout = this.layout;
        Surface portal = portal();
        Surface grassTop = Textures.read(GRASS_TOP);
        Surface grassSide = Textures.read(GRASS_SIDE);
        Surface dirt = Textures.read(DIRT);

        return () -> Scene.paint(layout, scale, portal, grassTop, grassSide, dirt);
    }

    private Textures.Entry logo() {
        Rect logo = layout.logo();
        int fitting = Scene.fittingScale(logo.w(), logo.h(), scale);

        return TEXTURES.get("logo/" + logo.w() + "x" + logo.h() + "@" + fitting,
                () -> logoSource().resized(logo.w() * fitting, logo.h() * fitting));
    }

    private Surface logoSource() {
        if (logoSource == null) logoSource = Textures.read(LOGO);
        return logoSource;
    }

    private void paintFooter(Frame graphics) {
        Rect footer = layout.footer();
        int room = footer.w() - width(Fonts.Face.SMALL, copyright().getString()) - 8;
        String mod = "Péricles " + ScreenMod.version();
        String versions = "Minecraft " + SharedConstants.getCurrentVersion().name() + " · " + mod;

        String shown = width(Fonts.Face.SMALL, versions) <= room ? versions : fit(Fonts.Face.SMALL, mod, room);
        text(graphics, Fonts.Face.SMALL, shown, footer.x(), footer.y(), Paint.MUTED);
    }

    private void draw(Frame graphics, Textures.Entry texture, Rect where) {
        graphics.blit(texture, where.x(), where.y(), where.w(), where.h(), 0xFFFFFFFF);
    }

    private void text(Frame graphics, Fonts.Face face, String text, int x, int y, int color) {
        if (text.isEmpty()) return;

        Fonts.draw(graphics, TEXTURES, font, face, scale, text, x, y, color);
    }

    private int width(Fonts.Face face, String text) {
        return Fonts.width(font, face, scale, text);
    }

    private String fit(Fonts.Face face, String text, int max) {
        return Ellipsis.fit(text, candidate -> width(face, candidate), Math.max(max, 0));
    }
}
