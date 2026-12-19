package com.redescreen.mod.net;

import io.netty.buffer.ByteBuf;

final class Payloads {

    private Payloads() {}

    /**
     * Lê o corpo inteiro do pacote, guardando no máximo {@code keep} bytes. O que passar disso é
     * descartado sem erro: um erro aqui derrubaria a conexão, e quem lê a mensagem já recusa
     * qualquer coisa grande demais.
     */
    static byte[] read(ByteBuf buffer, int keep) {
        byte[] bytes = new byte[Math.min(buffer.readableBytes(), keep)];

        buffer.readBytes(bytes);
        buffer.skipBytes(buffer.readableBytes());

        return bytes;
    }
}
