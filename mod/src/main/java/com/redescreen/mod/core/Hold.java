package com.redescreen.mod.core;

/** Separa um toque rápido de uma tecla segurada, para uma tecla só servir para duas coisas. */
public final class Hold {

    public enum Result { NONE, TAP, HELD }

    /** A partir de quanto tempo é segurar. */
    public static final long LONG_MS = 180;

    private boolean waiting;

    private long since;

    /** {@code pressed} é se a tecla desceu desde a última leitura; {@code down}, se ela está embaixo agora. */
    public Result update(boolean pressed, boolean down, long now) {
        if (pressed) {
            waiting = true;
            since = now;
        }
        if (!waiting) return Result.NONE;
        if (!down) return end(Result.TAP);

        return now - since >= LONG_MS ? end(Result.HELD) : Result.NONE;
    }

    private Result end(Result result) {
        waiting = false;

        return result;
    }

    public void forget() {
        waiting = false;
    }
}
