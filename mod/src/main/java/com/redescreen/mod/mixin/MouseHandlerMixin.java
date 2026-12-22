package com.redescreen.mod.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.redescreen.mod.zoom.ZoomControl;
import net.minecraft.client.MouseHandler;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Com o zoom ligado, a roda ajusta o zoom e o mouse vira a câmera mais devagar. */
@Mixin(MouseHandler.class)
public abstract class MouseHandlerMixin {

    @Inject(method = "onScroll", at = @At("HEAD"), cancellable = true)
    private void screen$zoomWheel(long window, double x, double y, CallbackInfo info) {
        if (ZoomControl.scrolled(y)) info.cancel();
    }

    @WrapOperation(method = "turnPlayer", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/player/LocalPlayer;turn(DD)V"))
    private void screen$zoomTurn(LocalPlayer player, double yaw, double pitch, Operation<Void> turn) {
        turn.call(player, ZoomControl.turn(yaw), ZoomControl.turn(pitch));
    }
}
