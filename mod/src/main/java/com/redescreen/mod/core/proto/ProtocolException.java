package com.redescreen.mod.core.proto;

/** Mensagem do servidor fora do formato: é recusada inteira, nada dela é usado. */
public final class ProtocolException extends Exception {

    public ProtocolException(String message) {
        super(message);
    }
}
