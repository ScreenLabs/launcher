package com.redescreen.mod.mixin;

import com.redescreen.mod.net.JoinGap;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientCommonPacketListenerImpl;
import net.minecraft.network.protocol.common.ClientboundKeepAlivePacket;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Responde pela thread do jogo ao keep-alive que chega na troca de protocolo; ver {@link JoinGap}. */
@Mixin(ClientCommonPacketListenerImpl.class)
public abstract class KeepAliveMixin {

    @Inject(method = "handleKeepAlive", at = @At("HEAD"), cancellable = true)
    private void screen$waitForGame(ClientboundKeepAlivePacket packet, CallbackInfo info) {
        Minecraft client = Minecraft.getInstance();
        if (!JoinGap.isOpen() || client.isSameThread()) return;

        client.execute(() -> ((ClientCommonPacketListenerImpl) (Object) this).handleKeepAlive(packet));
        info.cancel();
    }
}
