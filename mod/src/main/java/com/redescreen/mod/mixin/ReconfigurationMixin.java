package com.redescreen.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapmethod.WrapMethod;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.redescreen.mod.net.JoinGap;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.network.protocol.game.ClientboundStartConfigurationPacket;
import org.spongepowered.asm.mixin.Mixin;

/** O caminho de volta, do jogo para a configuração, como numa troca de servidor pelo proxy. Ver {@link JoinGap}. */
@Mixin(ClientPacketListener.class)
public abstract class ReconfigurationMixin {

    @WrapMethod(method = "handleConfigurationStart")
    private void screen$joinGap(ClientboundStartConfigurationPacket packet, Operation<Void> original) {
        JoinGap.during(() -> original.call(packet));
    }
}
