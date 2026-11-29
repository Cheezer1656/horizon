use super::*;

impl Game<'_> {
    /// Synced entity metadata was updated on this client (`ClientboundSetEntityDataPacket`).
    pub(in crate::game) fn native_client_entity_metadata_updated(&mut self, entity: EntityRef) {
        self.fire_client_entity_metadata_updated(entity);
    }
}
