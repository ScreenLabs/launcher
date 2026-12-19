package com.redescreen.mod.mixin;

import com.redescreen.mod.MenuRedirect;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.Gui;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Troca o menu principal do jogo pelo do Screen, no único lugar por onde toda tela passa. */
@Mixin(Gui.class)
public abstract class MinecraftMixin {

    @Shadow
    @Final private Minecraft minecraft;

    @Shadow
    private boolean clientLevelTeardownInProgress;

    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen screen$ownMenu(Screen screen) {
        return MenuRedirect.select(screen, minecraft.level == null, clientLevelTeardownInProgress);
    }
}
