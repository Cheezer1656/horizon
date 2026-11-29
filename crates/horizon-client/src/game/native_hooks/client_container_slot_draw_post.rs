use super::*;

impl Game<'_> {
    /// After drawing slot `slot` of `container_id` at `rect`.
    pub(in crate::game) fn native_client_container_slot_draw_post(
        &self,
        container_id: i32,
        slot: i32,
        rect: [f32; 4],
        hovered: bool,
        draw: &mut HudBatch,
    ) {
        self.fire_client_container_slot_draw_post(container_id, slot, rect, hovered, draw);
    }
}
