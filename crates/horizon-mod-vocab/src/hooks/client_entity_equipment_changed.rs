//! The `client_entity_equipment_changed` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Fired on a logged-in client right after `ClientboundSetEquipmentPacket` updates an
    /// equipment `slot` on `entity` (read the new stack via `entity.client_equipment(host, slot)`).
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client counterpart to LivingEquipmentChangeEvent)"
    )]
    fn client_entity_equipment_changed();
}
