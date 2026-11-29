//! The `client_entity_metadata_updated` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Fired on a logged-in client right after `ClientboundSetEntityDataPacket` updates synced
    /// metadata on `entity` (custom name, health, shared flags, display contents, dropped item
    /// stack, etc.). Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client mods mixin SynchedEntityData.assignValues)"
    )]
    fn client_entity_metadata_updated();
}
