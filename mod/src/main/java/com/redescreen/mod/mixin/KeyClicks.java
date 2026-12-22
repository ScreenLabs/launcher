package com.redescreen.mod.mixin;

import net.minecraft.client.KeyMapping;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Os toques que uma ação do jogo ainda não leu, para devolver um a ela sem repetir o toque nas outras da mesma tecla. */
@Mixin(KeyMapping.class)
public interface KeyClicks {

    @Accessor("clickCount")
    int screen$clicks();

    @Accessor("clickCount")
    void screen$setClicks(int clicks);
}
