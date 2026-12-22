package com.redescreen.mod.shortcuts;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Hold;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Shortcut;
import com.redescreen.mod.core.SlimeMood;
import com.redescreen.mod.core.Wheel;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.mixin.KeyClicks;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Util;

/**
 * A roda de comandos da Rede Screen. Fica aberta enquanto a tecla está
 * pressionada; soltar sobre uma opção manda o comando dela, e soltar no meio ou
 * apertar Esc não manda nada.
 */
public final class ShortcutWheel extends StyledScreen {

    private static final String NOTHING = "Nenhum atalho disponível aqui";

    private static final Hold HOLD = new Hold();

    /** O atalho em que a tecla foi solta, até o próximo tick. */
    private static Shortcut waiting;

    private final List<Shortcut> shortcuts;

    private final List<WheelPainter.Slice> slices = new ArrayList<>();

    private final List<Boolean> available;

    /** A opção na direção do mouse, e a mesma se ela pode ser usada. */
    private int picked = -1;

    private int lit = -1;

    private ShortcutWheel(List<Shortcut> shortcuts, List<Boolean> available) {
        super(Component.literal("Atalhos da Screen"), null, Feature.SHORTCUTS);
        this.shortcuts = available.contains(true) ? shortcuts : List.of();
        this.available = available;
    }

    public static void install() {
        ClientApi.hideCrosshair(() -> ClientApi.current(Minecraft.getInstance()) instanceof ShortcutWheel);
        ClientTickEvents.START_CLIENT_TICK.register(client -> ScreenMod.guarded(Feature.SHORTCUTS, "ler a tecla", () -> tick(client)));
    }

    /** Roda antes de o jogo ler as teclas dele, para decidir primeiro o que fazer com o botão dividido. */
    private static void tick(Minecraft client) {
        if (waiting != null) send(client);
        boolean pressed = drain(Keys.SHORTCUTS);
        if (!ScreenMod.settings().shortcuts() || ClientApi.current(client) != null || !ScreenMod.onScreen(client)) {
            HOLD.forget();
            return;
        }

        KeyMapping pick = client.options.keyPickItem;
        if (!Keys.SHORTCUTS.same(pick)) {
            // Um toque tão curto que a tecla já subiu não abre: a roda nunca veria a tecla ser solta.
            if (pressed && Keys.SHORTCUTS.isDown()) open(client);
            return;
        }

        switch (HOLD.update(drain(pick), Keys.SHORTCUTS.isDown(), Util.getMillis())) {
            case HELD -> open(client);
            // Devolve o toque ao jogo, que escolhe o bloco ainda neste tick.
            case TAP -> ((KeyClicks) pick).screen$setClicks(((KeyClicks) pick).screen$clicks() + 1);
            case NONE -> {
            }
        }
    }

    private static boolean drain(KeyMapping key) {
        boolean pressed = false;
        while (key.consumeClick()) pressed = true;

        return pressed;
    }

    private static void open(Minecraft client) {
        ClientApi.open(client, new ShortcutWheel(ScreenMod.shortcuts(), available(client)));
    }

    /**
     * Quais atalhos este servidor aceita agora, na ordem da roda. Os outros ficam
     * apagados: cada um tem sempre o mesmo lugar. Um comando escrito pelo jogador
     * vale sempre, porque o servidor pode não contar todos que tem.
     */
    static List<Boolean> available(Minecraft client) {
        return ScreenMod.shortcuts().stream()
                .map(shortcut -> ScreenMod.config().shortcuts().stream().noneMatch(own -> own.command().equals(shortcut.command()))
                        || ClientApi.knowsCommand(client, shortcut.name()))
                .toList();
    }

    @Override
    protected void build() {
        WheelPainter.prepare(shortcuts.size());

        slices.clear();
        for (int i = 0; i < shortcuts.size(); i++)
            slices.add(new WheelPainter.Slice(shortcuts.get(i).label(), available.get(i) ? ItemIcons.stack(shortcuts.get(i).icon()) : null, !available.get(i)));
    }

    @Override
    protected void behind(Frame graphics) {
        veil(graphics, 0x58);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        double dx = mouseX - width / 2.0;
        double dy = mouseY - middle();
        point(dx, dy);

        float grown = 0.8f + 0.2f * entrance();
        Art.scaled(graphics, width / 2f, middle(), grown, () -> WheelPainter.paint(graphics, this, slices, lit, face(dx, dy)));
        name(graphics);
    }

    private void point(double dx, double dy) {
        picked = Wheel.pick(dx, dy, shortcuts.size());
        lit = picked >= 0 && available.get(picked) ? picked : -1;
    }

    private int middle() {
        return height / 2 - Wheel.LIFT;
    }

    /** O Péricles olha para a opção escolhida. */
    private SlimeMood.Face face(double dx, double dy) {
        if (shortcuts.isEmpty()) return SlimeMood.Face.BLINK;
        if (picked < 0) return SlimeMood.Face.OPEN;
        if (Math.abs(dx) > Math.abs(dy)) return dx < 0 ? SlimeMood.Face.LEFT : SlimeMood.Face.RIGHT;

        return dy < 0 ? SlimeMood.Face.UP : SlimeMood.Face.DOWN;
    }

    /** A placa em cima da roda: o que vai acontecer ao soltar a tecla. */
    private void name(Frame graphics) {
        Shortcut chosen = picked < 0 ? null : shortcuts.get(picked);
        String title = shortcuts.isEmpty() ? NOTHING : chosen == null ? "Aponte e solte" : chosen.label();
        String command = chosen == null ? "" : lit < 0 ? "não tem aqui" : "/" + chosen.command();

        int titleWidth = width(Fonts.Face.BOLD, title);
        int commandWidth = command.isEmpty() ? 0 : Math.min(120, width(Fonts.Face.SMALL, command)) + 6;
        int wide = titleWidth + commandWidth + 16;
        Rect plate = new Rect((width - wide) / 2, middle() - Wheel.SIZE / 2 - Wheel.NAME_HEIGHT, wide, Wheel.NAME_HEIGHT - 2);

        Art.plate(graphics, textures(), "name", plate, () -> Chrome.card(plate.w(), plate.h()));
        text(graphics, Fonts.Face.BOLD, title, plate.x() + 8, Fonts.centred(Fonts.Face.BOLD, plate.y(), plate.h() - 1), Paint.INK);
        if (!command.isEmpty()) text(graphics, Fonts.Face.SMALL, fit(Fonts.Face.SMALL, command, 120), plate.x() + 14 + titleWidth,
                Fonts.centred(Fonts.Face.SMALL, plate.y() + 1, plate.h() - 1), 0xFFFFB84D);
    }

    @Override
    public boolean keyReleased(KeyEvent event) {
        if (!Keys.SHORTCUTS.matches(event)) return super.keyReleased(event);

        finish();
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (!Keys.SHORTCUTS.matchesMouse(event)) return super.mouseReleased(event);

        finish();
        return true;
    }

    private void finish() {
        // Com o jogo lento o mouse já andou desde o último quadro: vale onde ele está agora.
        point(minecraft.mouseHandler.getScaledXPos(minecraft.getWindow()) - width / 2.0, minecraft.mouseHandler.getScaledYPos(minecraft.getWindow()) - middle());
        waiting = lit < 0 ? null : shortcuts.get(lit);
        onClose();
    }

    /** Trocar de janela também solta a tecla, às vezes antes de o jogo saber da troca; no tick seguinte ele já sabe. */
    private static void send(Minecraft client) {
        Shortcut chosen = waiting;
        waiting = null;
        ClientPacketListener connection = client.getConnection();
        if (connection == null || !client.isWindowActive() || !ScreenMod.onScreen(client)) return;

        connection.sendCommand(chosen.command());
        ScreenMod.change(settings -> settings.withWheelSeen(true));
        ScreenMod.saveSettings();
    }
}
