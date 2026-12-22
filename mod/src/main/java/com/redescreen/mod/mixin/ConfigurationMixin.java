package com.redescreen.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.redescreen.mod.net.JoinGap;
import net.minecraft.client.multiplayer.ClientConfigurationPacketListenerImpl;
import net.minecraft.network.protocol.configuration.ClientboundFinishConfigurationPacket;
import org.spongepowered.asm.mixin.Mixin;

/** O fim da entrada: da configuração para o jogo. Ver {@link JoinGap}. */
@Mixin(ClientConfigurationPacketListenerImpl.class)
public abstract class ConfigurationMixin {

    @WrapMethod(method = "handleConfigurationFinished")
    private void screen$joinGap(ClientboundFinishConfigurationPacket packet, Operation<Void> original) {
        JoinGap.during(() -> original.call(packet));
    }
}
