package com.redescreen.mod.core;

/** O status do servidor em palavras, para a pílula e para os números do cartão. */
public final class StatusText {

    /** Acima disso o número vira "99999+": um servidor mentiroso não estica o menu. */
    public static final int MAX_SHOWN = 99_999;

    private static final String NONE = "—";

    private StatusText() {
    }

    public static String pill(ServerState state, String serverName) {
        return serverName + " · " + switch (state) {
            case ServerState.Checking checking -> "conferindo…";
            case ServerState.Online online -> capped(online.players()) + " online · " + capped(online.pingMs()) + " ms";
            case ServerState.Offline offline -> "fora do ar";
        };
    }

    public static String players(ServerState state) {
        return state instanceof ServerState.Online online ? capped(online.players()) : NONE;
    }

    public static int dot(ServerState state) {
        return switch (state) {
            case ServerState.Checking checking -> Paint.MUTED;
            case ServerState.Online online -> Paint.GOOD;
            case ServerState.Offline offline -> Paint.BAD;
        };
    }

    private static String capped(long number) {
        return number > MAX_SHOWN ? MAX_SHOWN + "+" : String.valueOf(Math.max(number, 0));
    }
}
