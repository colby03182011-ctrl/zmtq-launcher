package gg.zmtq.client.fabric.mixin;

import gg.zmtq.client.fabric.ZmtqFabric;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.Mouse;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** While zooming, the scroll wheel changes zoom instead of the hotbar slot. */
@Mixin(Mouse.class)
public abstract class MouseMixin {
    @Inject(method = "onMouseScroll", at = @At("HEAD"), cancellable = true, require = 0)
    private void zmtq$scroll(long window, double horizontal, double vertical, CallbackInfo ci) {
        if (ZmtqFabric.CORE == null || MinecraftClient.getInstance().currentScreen != null) return;
        if (vertical != 0 && ZmtqFabric.CORE.zoom.onScroll(vertical)) ci.cancel();
    }
}
