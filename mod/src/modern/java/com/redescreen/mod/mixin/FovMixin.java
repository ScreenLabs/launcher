package com.redescreen.mod.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import com.redescreen.mod.zoom.ZoomControl;
import net.minecraft.client.Camera;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** O zoom do Péricles no campo de visão do mundo. O da mão tem um cálculo próprio e fica como está. */
@Mixin(Camera.class)
public abstract class FovMixin {

    @ModifyReturnValue(method = "calculateFov", at = @At("RETURN"))
    private float screen$zoom(float degrees) {
        return ZoomControl.fov(degrees);
    }
}
