package com.redescreen.mod.mixin;

import com.redescreen.mod.ScreenMod;
import net.minecraft.client.multiplayer.ClientHandshakePacketListenerImpl;
import net.minecraft.network.DisconnectionDetails;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** O jogo mostra por que a entrada foi recusada, mas não anota; sem isso o log não ajuda quem reclama. */
@Mixin(ClientHandshakePacketListenerImpl.class)
public abstract class LoginMixin {

    @Inject(method = "onDisconnect", at = @At("HEAD"))
    private void screen$logReason(DisconnectionDetails details, CallbackInfo info) {
        ScreenMod.LOGGER.warn("Entrada no servidor recusada: {}", details.reason().getString());
    }
}
