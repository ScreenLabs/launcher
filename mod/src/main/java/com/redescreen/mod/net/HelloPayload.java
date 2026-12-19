package com.redescreen.mod.net;

import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/** Canal {@code screen:hello}: o mod se apresenta ao servidor (protocolo e versão). */
public record HelloPayload(byte[] bytes) implements CustomPacketPayload {

    public static final Identifier ID = Identifier.fromNamespaceAndPath("screen", "hello");

    public static final Type<HelloPayload> TYPE = new Type<>(ID);

    public static final StreamCodec<RegistryFriendlyByteBuf, HelloPayload> CODEC = StreamCodec.of(
            (buffer, payload) -> buffer.writeBytes(payload.bytes()),
            buffer -> new HelloPayload(Payloads.read(buffer, 256)));

    @Override
    public Type<HelloPayload> type() {
        return TYPE;
    }
}
