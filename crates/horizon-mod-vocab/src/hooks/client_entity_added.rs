//! The `client_entity_added` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Fired on a logged-in client right after `ClientboundAddEntityPacket` spawns or replaces
    /// a tracked entity in the client world. `entity` is the newly tracked handle and `kind` is
    /// its namespaced entity type id (e.g. `"minecraft:armor_stand"`). Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client mods use EntityJoinLevelEvent / ClientLevel mixin)"
    )]
    fn client_entity_added();
}
