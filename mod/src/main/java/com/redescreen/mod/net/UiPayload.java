package com.redescreen.mod.net;

import com.redescreen.mod.core.proto.Wire;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/**
 * Canal {@code screen:ui}, nos dois sentidos. O conteúdo são bytes crus no formato de
 * {@link Wire}; aqui nada é interpretado.
 */
public record UiPayload(byte[] bytes) implements CustomPacketPayload {

    public static final Identifier ID = Identifier.fromNamespaceAndPath("screen", "ui");

    public static final Type<UiPayload> TYPE = new Type<>(ID);

    public static final StreamCodec<RegistryFriendlyByteBuf, UiPayload> CODEC = StreamCodec.of(
            (buffer, payload) -> buffer.writeBytes(payload.bytes()),
            buffer -> new UiPayload(Payloads.read(buffer, Wire.MAX_BYTES + 1)));

    @Override
    public Type<UiPayload> type() {
        return TYPE;
    }
}
