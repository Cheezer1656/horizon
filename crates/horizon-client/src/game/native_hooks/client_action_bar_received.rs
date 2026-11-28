use super::*;

impl Game<'_> {
    /// A server action-bar overlay message arrived via `SetActionBarText` or
    /// `SystemChat { overlay: true }`. Mods may edit `message` or cancel it.
    pub(in crate::game) fn native_client_action_bar_received(
        &mut self,
        from_system_chat: bool,
        message: &mut mod_api::Text,
        cancel: &mut bool,
    ) {
        self.fire_client_action_bar_received(from_system_chat, message, cancel);
    }

    /// Dispatches `client_action_bar_received`; returns `false` when cancelled.
    pub(in crate::game) fn action_bar_received(
        &mut self,
        from_system_chat: bool,
        line: &mut horizon_client::text::Text,
    ) -> bool {
        if !mod_api::__private::listened(mod_api::HookId::ClientActionBarReceived) {
            return true;
        }
        let Ok(mut message) = horizon_client_lib::api_text::to_api(line) else {
            return true;
        };
        let mut cancel = false;
        self.native_client_action_bar_received(from_system_chat, &mut message, &mut cancel);
        if let Ok(text) = horizon_client_lib::api_text::to_engine(&message) {
            *line = text;
        }
        !cancel
    }
}
