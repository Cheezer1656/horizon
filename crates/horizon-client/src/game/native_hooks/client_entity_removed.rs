use super::*;

impl Game<'_> {
    /// A tracked entity id is being removed from this client (`ClientboundRemoveEntitiesPacket`).
    pub(in crate::game) fn native_client_entity_removed(&mut self, entity_id: u32) {
        self.fire_client_entity_removed(entity_id);
    }
}
