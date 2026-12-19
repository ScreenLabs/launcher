package com.redescreen.mod.core;

/** Contagem de jogadores no menu. */
public final class StatusText {

    /** Acima disso o número vira "99999+": um servidor mentiroso não estica o menu. */
    public static final int MAX_SHOWN = 99_999;

    private StatusText() {
    }

    public static String players(ServerState state) {
        if (!(state instanceof ServerState.Online online)) return "";
        int players = online.players();
        return players == 1 ? "1 jogador online" : capped(players) + " jogadores online";
    }

    private static String capped(long number) {
        return number > MAX_SHOWN ? MAX_SHOWN + "+" : String.valueOf(Math.max(number, 0));
    }
}
