use super::*;

impl Game<'_> {
    /// Before drawing the vanilla container panel texture inside `rect`; draw a custom panel into
    /// `draw` and set `canceled` to suppress the vanilla panel texture.
    pub(in crate::game) fn native_client_container_background(
        &self,
        menu_kind: &str,
        rect: [f32; 4],
        rows: u32,
        draw: &mut HudBatch,
        canceled: &mut bool,
    ) {
        self.fire_client_container_background(menu_kind, rect, rows, draw, canceled);
    }
}
