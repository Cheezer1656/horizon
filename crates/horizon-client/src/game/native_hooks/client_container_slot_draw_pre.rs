use super::*;

impl Game<'_> {
    /// Before drawing slot `slot` of `container_id` at `rect`; draw custom slot visuals or set
    /// `canceled` to suppress vanilla's item draw.
    pub(in crate::game) fn native_client_container_slot_draw_pre(
        &self,
        container_id: i32,
        slot: i32,
        rect: [f32; 4],
        hovered: bool,
        draw: &mut HudBatch,
        canceled: &mut bool,
    ) {
        self.fire_client_container_slot_draw_pre(container_id, slot, rect, hovered, draw, canceled);
    }
}
