package com.redescreen.mod.core.chat;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Iterator;

/**
 * O que o jogador acabou de mandar, para reconhecer a própria mensagem quando o
 * servidor a devolve com prefixo e cores. Cada uma vale uma vez e por pouco tempo.
 */
public final class OwnMessages {

    private static final long REMEMBER_MS = 10_000;

    private static final int LIMIT = 16;

    private final Deque<Sent> sent = new ArrayDeque<>();

    private record Sent(String text, long at) {
    }

    public void sent(String text, long now) {
        String stripped = text.strip();
        if (stripped.isEmpty()) return;

        sent.addLast(new Sent(stripped, now));
        if (sent.size() > LIMIT) sent.removeFirst();
    }

    /** {@code line} acaba com algo que o jogador mandou e tem o nick dele antes disso. */
    public boolean takeIfOwn(String line, String nick, long now) {
        sent.removeIf(message -> now - message.at > REMEMBER_MS);

        String stripped = line.strip();
        for (Iterator<Sent> messages = sent.iterator(); messages.hasNext(); ) {
            String text = messages.next().text;
            if (!stripped.endsWith(text)) continue;
            if (Mention.find(stripped.substring(0, stripped.length() - text.length()), nick, 0) < 0) continue;

            messages.remove();
            return true;
        }

        return false;
    }
}
