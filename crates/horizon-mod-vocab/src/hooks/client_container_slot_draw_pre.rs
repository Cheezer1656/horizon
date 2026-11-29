//! The `client_container_slot_draw_pre` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before a container slot draws its item at `rect` (`[x, y, 16, 16]` in GUI pixels). Draw
    /// slot backgrounds/overlays into `draw`, or set `canceled` (or return `Flow::Cancel`) to
    /// suppress vanilla's item draw for this slot.
    #[hook(
        side = "client",
        contract = "cancel",
        cancellable = true,
        out = "canceled",
        neoforge = "none (client container slot pre-draw hook)"
    )]
    fn client_container_slot_draw_pre();
}
