//! The `client_container_background` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before a container or inventory screen draws its vanilla panel texture (`generic_54`,
    /// `shulker_box`, `furnace`, `crafting_table`, `inventory`) inside `rect`. Draw a custom
    /// panel into `draw` and set `canceled` (or return `Flow::Cancel`) to suppress the vanilla
    /// panel texture while keeping titles, slots, and foreground hooks.
    #[hook(
        side = "client",
        contract = "cancel",
        cancellable = true,
        out = "canceled",
        neoforge = "none (client container panel background replacement)"
    )]
    fn client_container_background();
}
