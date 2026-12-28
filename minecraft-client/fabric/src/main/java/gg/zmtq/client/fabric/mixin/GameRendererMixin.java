package gg.zmtq.client.fabric.mixin;

import gg.zmtq.client.fabric.ZmtqFabric;
import net.minecraft.client.render.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Zoom: scale the final FOV. Optional injection (require = 0): if a future version renames it, zoom just stops working instead of crashing. */
@Mixin(GameRenderer.class)
public abstract class GameRendererMixin {
    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true, require = 0)
    private void zmtq$zoom(CallbackInfoReturnable<Float> cir) {
        if (ZmtqFabric.CORE == null) return;
        double m = ZmtqFabric.CORE.zoom.multiplier();
        if (m != 1.0) cir.setReturnValue((float) (cir.getReturnValueF() * m));
    }
}
