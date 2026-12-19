package com.redescreen.mod;

import com.redescreen.mod.menu.ScreenMenu;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;

public final class MenuRedirect {
    private MenuRedirect() {}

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
    public static Screen select(Screen screen, boolean noLevel, boolean clientLevelTeardownInProgress) {
        if (!ScreenMod.GUARD.active()) return screen;

        if (screen instanceof ScreenMenu) {
            ScreenMod.LAST_SESSION.takeReturnToMenu();
            return screen;
        }

        boolean asksForTitle = screen == null
                ? noLevel && !clientLevelTeardownInProgress
                : screen.getClass() == TitleScreen.class;
        boolean leftScreenServer = !asksForTitle
                && screen != null
                && screen.getClass() == JoinMultiplayerScreen.class
                && noLevel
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
