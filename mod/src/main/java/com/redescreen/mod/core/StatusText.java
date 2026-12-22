package com.redescreen.mod.core;

/** Contagem de jogadores no menu; vazio sem resposta ou com o servidor vazio. */
public final class StatusText {

    /** Acima disso o número vira "99999+": um servidor mentiroso não estica o menu. */
    public static final int MAX_SHOWN = 99_999;

    private StatusText() {
    }

    public static String players(ServerState state) {
        if (!(state instanceof ServerState.Online online)) return "";
        int players = online.players();

        return players < 1 ? "" : capped(players) + " jogando agora";
    }

    private static String capped(long number) {
        return number > MAX_SHOWN ? MAX_SHOWN + "+" : String.valueOf(number);
    }
}
