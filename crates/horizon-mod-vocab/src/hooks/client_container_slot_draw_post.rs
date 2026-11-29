//! The `client_container_slot_draw_post` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// After a container slot drew its item and decorations at `rect` (`[x, y, 16, 16]` in GUI
    /// pixels), before tooltips and the carried stack.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (client container slot post-draw hook)"
    )]
    fn client_container_slot_draw_post();
}
