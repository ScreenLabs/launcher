package com.redescreen.mod.mixin;

import com.redescreen.mod.net.JoinGap;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientConfigurationPacketListenerImpl;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Marca o instante da entrada em que o cliente ainda não pode responder ao servidor. */
@Mixin(ClientConfigurationPacketListenerImpl.class)
public abstract class ConfigurationMixin {

    @Inject(method = "handleConfigurationFinished", at = @At("HEAD"))
    private void screen$enterGap(CallbackInfo info) {
        // O jogo chama primeiro na thread da rede, só para repassar à do jogo.
        if (Minecraft.getInstance().isSameThread()) JoinGap.enter();
    }

    @Inject(method = "handleConfigurationFinished", at = @At("RETURN"))
    private void screen$leaveGap(CallbackInfo info) {
        JoinGap.leave();
    }
}
