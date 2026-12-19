package com.redescreen.mod.mixin;

import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.menu.ScreenMenu;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.multiplayer.ClientLevel;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/** Troca o menu principal do jogo pelo do Screen, no único lugar por onde toda tela passa. */
@Mixin(Minecraft.class)
public abstract class MinecraftMixin {

    @Shadow
    public ClientLevel level;

    @Shadow
    private boolean clientLevelTeardownInProgress;

    /**
     * {@code null} sem mundo carregado é o jeito do jogo de pedir o menu
     * principal. Só a classe exata do menu vanilla é trocada: tela de outro mod
     * que herda dela passa direto.
     *
     * <p>Ao sair de um servidor o jogo não pede o menu, pede a lista de
     * servidores. Se o servidor era o do Screen, a primeira lista pedida depois
     * da saída vira o menu do Screen; a lembrança vale uma vez e é apagada
     * sempre que o menu aparece, então o botão Multijogador continua abrindo a
     * lista.
     */
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen screen$ownMenu(Screen screen) {
        if (!ScreenMod.GUARD.active()) return screen;

        if (screen instanceof ScreenMenu) {
            ScreenMod.LAST_SESSION.takeReturnToMenu();
            return screen;
        }

        boolean asksForTitle = screen == null
                ? level == null && !clientLevelTeardownInProgress
                : screen.getClass() == TitleScreen.class;
        boolean leftScreenServer = !asksForTitle
                && screen != null
                && screen.getClass() == JoinMultiplayerScreen.class
                && level == null
                && ScreenMod.LAST_SESSION.takeReturnToMenu();
        if (!asksForTitle && !leftScreenServer) return screen;

        ScreenMod.LAST_SESSION.takeReturnToMenu();

        try {
            return new ScreenMenu();
        } catch (Exception | LinkageError error) {
            ScreenMod.menuFailed("abrir", error);
            return screen;
        }
    }
}
