//! The `client_action_bar_received` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A server action-bar overlay message arrived on the client, via either
    /// `ClientboundSetActionBarTextPacket` (`from_system_chat == false`) or
    /// `ClientboundSystemChatPacket { overlay: true }` (`from_system_chat == true`, after
    /// `client_chat_received` accepts it). Replace `message` to change the displayed action bar,
    /// or set `cancel` to suppress updating the overlay. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        cancellable = true,
        neoforge = "none (SetActionBarText bypasses ClientChatReceivedEvent)"
    )]
    fn client_action_bar_received();
}
