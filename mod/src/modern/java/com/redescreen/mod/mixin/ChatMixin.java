package com.redescreen.mod.mixin;

import com.redescreen.mod.chat.ChatMentions;
import net.minecraft.client.gui.components.ChatComponent;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Toda linha do chat passa por aqui antes de aparecer. A assinatura da mensagem não é tocada. */
@Mixin(ChatComponent.class)
public abstract class ChatMixin {

    @ModifyVariable(method = "addMessage(Lnet/minecraft/network/chat/Component;Lnet/minecraft/network/chat/MessageSignature;Lnet/minecraft/client/multiplayer/chat/GuiMessageSource;Lnet/minecraft/client/multiplayer/chat/GuiMessageTag;)V", at = @At("HEAD"), argsOnly = true)
    private Component screen$mentions(Component line) {
        return ChatMentions.incoming(line);
    }
}
