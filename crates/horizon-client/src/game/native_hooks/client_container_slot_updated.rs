use super::*;

impl Game<'_> {
    /// Server synced slot `slot` of `container_id` (`ContainerSetSlot`, `ContainerSetContent`,
    /// or `SetPlayerInventory`).
    pub(in crate::game) fn native_client_container_slot_updated(
        &self,
        container_id: i32,
        slot: i32,
        stack: Option<&ItemStack>,
        full_sync: bool,
    ) {
        self.fire_client_container_slot_updated(container_id, slot, stack, full_sync);
    }
}
