//! The `client_container_slot_updated` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client updated slot `slot` of container `container_id` from a server sync packet
    /// (`ContainerSetSlot`, `ContainerSetContent`, or `SetPlayerInventory`). `full_sync` is true
    /// when the update came from `ContainerSetContent`.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (client container slot sync notification)"
    )]
    fn client_container_slot_updated();
}
