//! The `hud_drawn` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The HUD and open screens have been drawn into the HUD color target (see [`HudDrawn`]),
    /// before HDR HUD compositing onto the frame.
    #[hook(
        side = "client",
        contract = "listen",
        target = "mod_render::render::hud_drawn",
        neoforge = "none (native post-HUD render slot)"
    )]
    fn hud_drawn();
}
