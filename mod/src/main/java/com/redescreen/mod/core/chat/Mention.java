package com.redescreen.mod.core.chat;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Acha o nick do jogador numa linha do chat, como palavra inteira e sem ligar para maiúsculas. */
public final class Mention {

    /** Um pedaço do trecho {@code part} da linha; {@code hit} é o nick. */
    public record Piece(int part, String text, boolean hit) {
    }

    /** O que costuma separar quem fala do que foi dito. */
    private static final String SPEECH_MARKS = ":>»›→➜";

    /** As linhas do jogo em que alguém fala, e em qual argumento está o nome da pessoa. */
    private static final Map<String, Integer> SPEAKER = Map.of(
            "chat.type.text", 0,
            "chat.type.announcement", 0,
            "chat.type.emote", 0,
            "chat.type.team.text", 1,
            "commands.message.display.incoming", 0);

    private Mention() {
    }

    /**
     * A linha inteira cortada em volta de cada citação, ou vazio se não há
     * nenhuma. {@code parts} são os trechos de cor diferente: o nick pode
     * começar num e acabar no outro.
     */
    public static List<Piece> split(List<String> parts, String nick) {
        String line = String.join("", parts);
        int hit = find(line, nick, 0);
        if (hit < 0) return List.of();

        List<Piece> pieces = new ArrayList<>();
        int start = 0;
        for (int part = 0; part < parts.size(); part++) {
            int end = start + parts.get(part).length();

            for (int at = start; at < end; ) {
                while (hit >= 0 && hit + nick.length() <= at) hit = find(line, nick, hit + nick.length());

                boolean inside = hit >= 0 && at >= hit;
                int stop = hit < 0 ? end : Math.min(end, inside ? hit + nick.length() : hit);
                pieces.add(new Piece(part, line.substring(at, stop), inside));
                at = stop;
            }
            start = end;
        }

        return List.copyOf(pieces);
    }

    /** O nick está no lugar de quem fala ({@code [VIP] Ana: oi}), e não no meio do que foi dito. */
    public static boolean speaks(String line, String nick) {
        int hit = find(line, nick, 0);
        if (hit < 0) return false;

        for (int i = 0; i + 1 < line.length(); i++) {
            if (SPEECH_MARKS.indexOf(line.charAt(i)) >= 0 && line.charAt(i + 1) == ' ') return i >= hit + nick.length();
        }

        return false;
    }

    /**
     * Se uma linha com esta chave de tradução pode ser alguém falando. As do
     * próprio jogo (entrada, morte, conquista, resposta de comando) não são.
     */
    public static boolean counts(String translationKey) {
        return plain(translationKey) || SPEAKER.containsKey(translationKey);
    }

    /**
     * Texto montado pelo servidor, sem dizer quem fala: uma linha comum
     * ({@code null}) ou um formato dele, como o {@code "%s"} do Paper.
     */
    public static boolean plain(String translationKey) {
        return translationKey == null || translationKey.indexOf('%') >= 0;
    }

    /** Numa linha do próprio jogo, o nome de quem fala vem separado em {@code args}, talvez com prefixo. */
    public static boolean spokenBy(String translationKey, List<String> args, String nick) {
        Integer speaker = SPEAKER.get(translationKey);

        return speaker != null && speaker < args.size() && find(args.get(speaker), nick, 0) >= 0;
    }

    static int find(String line, String nick, int from) {
        if (nick.isEmpty()) return -1;

        for (int at = from; at + nick.length() <= line.length(); at++) {
            if (!line.regionMatches(true, at, nick, 0, nick.length())) continue;

            boolean opens = at == 0 || !inNick(line.charAt(at - 1));
            int end = at + nick.length();
            if (opens && (end == line.length() || !inNick(line.charAt(end)))) return at;
        }

        return -1;
    }

    private static boolean inNick(char letter) {
        return letter == '_' || Character.isLetterOrDigit(letter);
    }
}
