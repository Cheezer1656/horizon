use super::*;

impl Game<'_> {
    /// A tracked entity was spawned or replaced on this client (`ClientboundAddEntityPacket`).
    pub(in crate::game) fn native_client_entity_added(&mut self, entity: EntityRef, kind: &str) {
        self.fire_client_entity_added(entity, kind);
    }
}
