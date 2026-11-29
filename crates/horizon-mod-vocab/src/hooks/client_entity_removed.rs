//! The `client_entity_removed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Fired on a logged-in client when `ClientboundRemoveEntitiesPacket` removes an entity id
    /// from the client world, right before the entity is dropped from client tables so listeners
    /// may still inspect `host.entity(entity_id)` if needed. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client mods use EntityLeaveLevelEvent / ClientLevel mixin)"
    )]
    fn client_entity_removed();
}
