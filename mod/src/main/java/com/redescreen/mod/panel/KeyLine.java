package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Ellipsis;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import net.minecraft.client.KeyMapping;

/** A dica de um recurso que tem tecla: "Segure", a tecla, que se troca com um clique, e o que ela faz. */
final class KeyLine {

    private static final Fonts.Face FACE = Fonts.Face.SMALL;

    private static final String HOLD = "Segure";

    private final ButtonHost host;

    private final Rect line;

    private final KeyMapping key;

    private final String before;

    private final String after;

    private final int color;

    private final KeyCap cap;

    /** {@code name} é o do recurso, para a narração. */
    KeyLine(ButtonHost host, KeyChoice choice, Rect line, KeyMapping key, String name, String hint) {
        this.host = host;
        this.line = line;
        this.key = key;

        boolean waiting = choice.waiting(key);
        String taken = choice.taken(key);
        before = waiting || taken != null || key.isUnbound() ? "" : HOLD;
        int x = line.x() + (before.isEmpty() ? 0 : width(before) + 3);
        cap = KeyCap.at(host, x, line.y() - 1, line.right() - x, key, name, waiting, () -> choice.ask(key));

        // Uma dica cortada no meio não ajuda; o aviso de tecla repetida, mesmo cortado, sim.
        int room = line.right() - from();
        String text = waiting ? "Esc desiste" : taken != null ? "já é " + taken : key.isUnbound() ? "" : hint;
        after = taken != null ? Ellipsis.fit(text, this::width, Math.max(0, room)) : width(text) <= room ? text : "";
        color = taken != null ? Paint.WARN : Paint.MUTED;
    }

    private int width(String text) {
        return Fonts.width(host.font(), FACE, host.scale(), text);
    }

    private int from() {
        return cap.getX() + cap.getWidth() + 4;
    }

    KeyCap cap() {
        return cap;
    }

    /** O ponto está na tecla que espera por {@code asked}. */
    boolean asks(KeyMapping asked, double x, double y) {
        return key == asked && cap.isMouseOver(x, y);
    }

    void paint(Frame graphics) {
        // Na altura do texto da tecla, que fica um pouco acima do pé dela.
        int y = Fonts.centred(FACE, line.y() - 1, line.h());
        write(graphics, before, line.x(), y, Paint.MUTED);
        write(graphics, after, from(), y, color);
    }

    private void write(Frame graphics, String text, int x, int y, int ink) {
        if (!text.isEmpty()) Fonts.draw(graphics, host.textures(), host.font(), FACE, host.scale(), text, x, y, ink);
    }
}
