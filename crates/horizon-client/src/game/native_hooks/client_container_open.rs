use super::*;

impl Game<'_> {
    /// Server opened a container menu (`OpenScreen`) on the client; set
    /// `replace_with_mod_screen` to `Some(mod_id)` to render a mod screen instead while keeping
    /// the server container menu active.
    pub(in crate::game) fn native_client_container_open(
        &self,
        container_id: i32,
        menu_kind: &str,
        title: &Text,
        replace_with_mod_screen: &mut Option<String>,
    ) {
        self.fire_client_container_open(container_id, menu_kind, title, replace_with_mod_screen);
    }
}
