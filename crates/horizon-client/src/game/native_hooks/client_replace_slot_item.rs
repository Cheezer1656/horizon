use super::*;

impl Game<'_> {
    /// Visual-only slot item replacement when rendering a container slot or its hovered tooltip.
    pub(in crate::game) fn native_client_replace_slot_item(
        &self,
        container_id: i32,
        slot: i32,
        stack: &mut Option<ItemStack>,
    ) {
        self.fire_client_replace_slot_item(container_id, slot, stack);
    }
}
