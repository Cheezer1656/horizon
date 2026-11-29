use super::*;

impl Game<'_> {
    /// Transforms client-rendered text before font measurement, splitting, and drawing.
    pub(in crate::game) fn native_client_text_transform(text: &mut Text) {
        Self::fire_client_text_transform(text);
    }
}
