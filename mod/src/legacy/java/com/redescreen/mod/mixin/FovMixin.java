package com.redescreen.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.redescreen.mod.zoom.ZoomControl;
import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** O zoom do Péricles no campo de visão do mundo. O da mão ({@code world} falso) fica como está. */
@Mixin(GameRenderer.class)
public abstract class FovMixin {

    @ModifyReturnValue(method = "getFov", at = @At("RETURN"))
    private float screen$zoom(float degrees, Camera camera, float partialTick, boolean world) {
        return world ? ZoomControl.fov(degrees) : degrees;
    }
}
