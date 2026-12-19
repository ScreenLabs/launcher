package com.redescreen.mod.core;

/** O que o menu sabe do servidor agora. */
public sealed interface ServerState {

    /** Ainda sem nenhuma resposta. */
    record Checking() implements ServerState {}

    record Online(int players, int max, long pingMs) implements ServerState {}

    record Offline() implements ServerState {}
}
