use super::*;

impl Game<'_> {
    /// Synced equipment on `entity` changed for `slot` (`ClientboundSetEquipmentPacket`).
    pub(in crate::game) fn native_client_entity_equipment_changed(
        &mut self,
        entity: EntityRef,
        slot: EquipmentSlot,
    ) {
        self.fire_client_entity_equipment_changed(entity, slot);
    }
}
