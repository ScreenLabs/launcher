package com.redescreen.mod.core.proto;

import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;

/**
 * Leitura dos bytes que vêm do servidor. Nada aqui confia no que leu: todo número é conferido
 * contra o teto dele e contra os bytes que ainda restam antes de virar tamanho de alguma coisa.
 */
final class ByteReader {

    private final byte[] bytes;
    private int at;

    ByteReader(byte[] bytes) {
        this.bytes = bytes;
    }

    int remaining() {
        return bytes.length - at;
    }

    int u8() throws ProtocolException {
        if (remaining() < 1) {
            throw new ProtocolException("a mensagem acabou antes da hora");
        }
        return bytes[at++] & 0xFF;
    }

    int i32() throws ProtocolException {
        int value = 0;
        for (int i = 0; i < 4; i++) {
            value = (value << 8) | u8();
        }
        return value;
    }

    long i64() throws ProtocolException {
        long value = 0;
        for (int i = 0; i < 8; i++) {
            value = (value << 8) | u8();
        }
        return value;
    }

    /** Número sem sinal em até 5 bytes; o que passar de 31 bits é recusado. */
    int varint() throws ProtocolException {
        int value = raw();
        if (value < 0) {
            throw new ProtocolException("número negativo");
        }
        return value;
    }

    /** Número com sinal (zigzag), limitado a {@code -limit..limit}. */
    int signed(int limit) throws ProtocolException {
        int raw = raw();
        int value = (raw >>> 1) ^ -(raw & 1);
        if (value < -limit || value > limit) {
            throw new ProtocolException("posição fora do limite");
        }
        return value;
    }

    /** Número sem sinal limitado a {@code 0..max}. */
    int bounded(int max) throws ProtocolException {
        int value = varint();
        if (value > max) {
            throw new ProtocolException("tamanho fora do limite");
        }
        return value;
    }

    /**
     * Quantidade de itens que vêm a seguir. Cada item ocupa pelo menos um byte, então uma
     * quantidade maior que os bytes restantes já é mentira e é recusada antes de qualquer lista
     * ser criada.
     */
    int count(int max) throws ProtocolException {
        int value = varint();
        if (value > max || value > remaining()) {
            throw new ProtocolException("quantidade fora do limite");
        }
        return value;
    }

    String str(int maxBytes) throws ProtocolException {
        int size = count(maxBytes);
        try {
            String text = StandardCharsets.UTF_8.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(bytes, at, size))
                .toString();
            at += size;
            return text;
        } catch (CharacterCodingException e) {
            throw new ProtocolException("texto que não é UTF-8");
        }
    }

    void end() throws ProtocolException {
        if (remaining() != 0) {
            throw new ProtocolException("sobraram bytes no fim");
        }
    }

    private int raw() throws ProtocolException {
        int value = 0;
        for (int index = 0; index < 5; index++) {
            int next = u8();
            if (index == 4 && next > 0x0F) {
                throw new ProtocolException("número longo demais");
            }
            value |= (next & 0x7F) << (index * 7);
            if ((next & 0x80) == 0) {
                return value;
            }
        }
        throw new ProtocolException("número longo demais");
    }
}
