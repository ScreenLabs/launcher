package com.redescreen.mod.ui;

import com.mojang.blaze3d.platform.InputConstants;
import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.proto.UiOpen;
import com.redescreen.mod.core.proto.UiOpen.Box;
import com.redescreen.mod.core.proto.UiOpen.Hotspot;
import com.redescreen.mod.core.proto.Wire;
import com.redescreen.mod.core.ui.PackShader;
import com.redescreen.mod.core.ui.ScreenFit;
import com.redescreen.mod.core.ui.ScreenLife;
import java.net.URISyntaxException;
import java.util.function.Consumer;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.gui.screens.ConfirmScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.util.Util;

/**
 * Uma tela que o servidor desenhou. O plugin {@code resourcepack} faz o layout e manda as peças;
 * aqui elas são pintadas nos pixels certos, com rolagem, destaque e tooltip do próprio jogo. O
 * que é clicado volta para o servidor como (token, índice da área).
 */
public final class ServerScreen extends ClientApi.GameScreen {

    private static final int SCROLL_STEP = 18;

    private static final int SCROLLBAR = 0x66FEFEFE;

    private final Consumer<byte[]> send;

    private UiOpen open;

    private FontDescription[] fonts;

    private OpPainter painter;

    private Component heading;

    private ScreenFit fit;

    private int scroll;

    /** Tela que um clique nosso abriu por cima (confirmação de link); enquanto ela está lá, não fechamos. */
    private Screen child;

    private final ScreenLife life = new ScreenLife();

    /** Só no modo dev: ponto que vale como posição do mouse ao pintar. */
    private int[] pinnedHover;

    private boolean failed;

    public ServerScreen(UiOpen open, Consumer<byte[]> send) {
        super(Component.empty());
        this.send = send;
        load(open);
    }

    public long token() {
        return open.token();
    }

    /** O servidor redesenhou: troca o conteúdo no lugar, sem perder a rolagem. */
    public void replace(UiOpen next) {
        load(next);
        life.redrawn();
        refit();
    }

    /** O servidor mandou fechar: sai sem avisar de volta. */
    public void closeFromServer() {
        life.closedByServer();
        if (ClientApi.current(minecraft) == this) ClientApi.open(minecraft, null);
    }

    /** Rola {@code pixels} para baixo (negativo sobe). */
    public void scrollBy(int pixels) {
        if (fit != null) scroll = fit.clamp(scroll + pixels);
    }

    /** Só para o modo dev: pinta como se o mouse estivesse neste ponto. */
    public void pinHover(int x, int y) {
        pinnedHover = new int[] {x, y};
    }

    /** Monta tudo antes de trocar: se uma parte falhar, a tela que estava continua inteira. */
    private void load(UiOpen next) {
        FontDescription[] nextFonts = Tooltips.fonts(next.fonts());
        OpPainter nextPainter = new OpPainter(next, nextFonts);
        Component nextHeading = next.title().runs().isEmpty() ? null : Tooltips.line(next.title(), nextFonts);

        open = next;
        fonts = nextFonts;
        painter = nextPainter;
        heading = nextHeading;
    }

    private void refit() {
        fit = ScreenFit.of(width, height, open.width(), open.height(), heading != null);
        scroll = fit.clamp(scroll);
    }

    @Override
    protected void init() {
        child = null;
        refit();
    }

    /**
     * O jogo mostrou esta tela de novo. Acontece quando uma dialog que entrou por cima fecha e
     * devolve a tela de baixo; se nesse meio tempo o servidor já ficou sabendo que ela fechou,
     * ela sai sozinha em vez de ficar na frente do jogador sem responder.
     */
    @Override
    public void added() {
        super.added();
        if (!life.over()) return;

        minecraft.schedule(() -> {
            if (ClientApi.current(minecraft) == this) ClientApi.open(minecraft, null);
        });
    }

    @Override
    public Component getNarrationMessage() {
        return heading == null ? super.getNarrationMessage() : heading;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return open.escape();
    }

    @Override
    public void onClose() {
        sendClosed();
        super.onClose();
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (event.isEscape() && !open.escape()) {
            askToLeave();
            return true;
        }

        return super.keyPressed(event);
    }

    /**
     * O servidor não deixa fechar esta tela com Esc. Como nas dialogs do jogo, o jogador nunca
     * fica preso: o Esc abre o mesmo aviso delas, com sair do servidor ou voltar.
     */
    private void askToLeave() {
        child = new ConfirmScreen(leave -> {
            if (!leave) {
                ClientApi.open(minecraft, this);
            } else if (minecraft.level != null) {
                minecraft.disconnectFromWorld(ClientLevel.DEFAULT_QUIT_MESSAGE);
            } else {
                sendClosed();
                ClientApi.open(minecraft, null);
            }
        }, Component.translatable("menu.custom_screen_info.title"), Component.translatable("menu.custom_screen_info.contents"),
                CommonComponents.disconnectButtonLabel(minecraft.isLocalServer()), CommonComponents.GUI_BACK);
        ClientApi.open(minecraft, child);
    }

    /**
     * O jogo tirou a tela. Se foi por causa de uma tela que um clique nosso abriu e que volta
     * para cá, nada muda; em qualquer outro caso o servidor fica sabendo que ela fechou.
     */
    @Override
    public void removed() {
        minecraft.schedule(() -> {
            Screen current = ClientApi.current(minecraft);
            if (current == this || (current != null && current == child)) return;

            sendClosed();
        });
    }

    private void sendClosed() {
        if (!life.tellClosed()) return;

        send.accept(Wire.closed(open.token()));
    }

    @Override
    public void paintScreen(Frame graphics, int mouseX, int mouseY, float partialTick) {
        if (failed || fit == null) return;

        try {
            if (pinnedHover == null) paint(graphics, mouseX, mouseY);
            else paint(graphics, pinnedHover[0], pinnedHover[1]);
        } catch (Exception | LinkageError error) {
            failed = true;
            ScreenMod.LOGGER.error("Tela do servidor falhou ao pintar e foi fechada", error);
            minecraft.schedule(() -> {
                if (ClientApi.current(minecraft) == this) onClose();
            });
        }
    }

    private void paint(Frame graphics, int mouseX, int mouseY) {
        if (heading != null) {
            graphics.drawString(font, heading, (width - font.width(heading)) / 2, (ScreenFit.TITLE_SPACE - font.lineHeight) / 2 + 1, 0xFFFFFFFF, true);
        }

        int left = fit.left();
        int top = fit.top() - scroll;

        graphics.raw().enableScissor(left, fit.top(), left + open.width(), fit.top() + fit.viewHeight());
        try {
            painter.paint(graphics, minecraft, left, top, scroll, scroll + fit.viewHeight());
            highlight(graphics, mouseX, mouseY, left, top);
        } finally {
            graphics.raw().disableScissor();
        }

        scrollbar(graphics, left + open.width() + 2);
    }

    private void highlight(Frame graphics, int mouseX, int mouseY, int left, int top) {
        int index = fit.hit(open.hotspots(), mouseX, mouseY, scroll);
        if (index < 0) return;

        Hotspot hotspot = open.hotspots().get(index);
        if (hotspot.group() >= 0) {
            Box box = open.boxes().get(hotspot.group());

            graphics.raw().fill(left + box.x(), top + box.y(), left + box.x() + box.w(), top + box.y() + box.h(), PackShader.HIGHLIGHT);
        } else {
            graphics.raw().fill(left + hotspot.x(), top + hotspot.y(), left + hotspot.x() + hotspot.w(), top + hotspot.y() + hotspot.h(), PackShader.HIGHLIGHT);
        }

        if (!hotspot.tooltip().isEmpty()) {
            graphics.raw().setComponentTooltipForNextFrame(font, Tooltips.lines(hotspot.tooltip(), fonts), mouseX, mouseY);
        }
    }

    private void scrollbar(Frame graphics, int x) {
        if (fit.maxScroll() <= 0 || fit.viewHeight() <= 0) return;

        int thumb = Math.max(8, fit.viewHeight() * fit.viewHeight() / open.height());
        int travel = fit.viewHeight() - thumb;
        int y = fit.top() + (int) ((long) travel * scroll / fit.maxScroll());

        graphics.raw().fill(x, y, x + 2, y + thumb, SCROLLBAR);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double scrollX, double scrollY) {
        if (fit == null || fit.maxScroll() <= 0) return false;

        scrollBy((int) Math.round(-scrollY * SCROLL_STEP));
        return true;
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (failed || life.over() || fit == null || event.button() != InputConstants.MOUSE_BUTTON_LEFT) return false;

        int index = fit.hit(open.hotspots(), event.x(), event.y(), scroll);
        if (index < 0) return false;

        try {
            activate(open.hotspots().get(index), index);
        } catch (Exception | LinkageError error) {
            ScreenMod.LOGGER.error("Clique na tela do servidor falhou", error);
        }
        return true;
    }

    private void activate(Hotspot hotspot, int index) throws URISyntaxException {
        switch (hotspot.kind()) {
            case CALLBACK -> send.accept(Wire.click(open.token(), index));
            case RUN_COMMAND -> {
                if (minecraft.player != null) clickCommandAction(minecraft.player, hotspot.value(), this);
            }
            case SUGGEST_COMMAND -> defaultHandleClickEvent(new ClickEvent.SuggestCommand(hotspot.value()), minecraft, this);
            case OPEN_URL -> defaultHandleClickEvent(new ClickEvent.OpenUrl(Util.parseAndValidateUntrustedUri(hotspot.value())), minecraft, this);
            case COPY -> defaultHandleClickEvent(new ClickEvent.CopyToClipboard(hotspot.value()), minecraft, this);
        }

        if (ClientApi.current(minecraft) != this) child = ClientApi.current(minecraft);
    }
}
