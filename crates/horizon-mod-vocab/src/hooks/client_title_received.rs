//! The `client_title_received` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A server title packet arrived on the client (`SetTitleText`, `SetSubtitleText`,
    /// `SetTitlesAnimation` or `ClearTitles`). For `ClientTitleKind::Title` and
    /// `ClientTitleKind::Subtitle`, `message` starts as the incoming component and may be
    /// replaced; for `Times` and `Clear`, `message` is empty. Set `cancel` to ignore the packet.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        cancellable = true,
        neoforge = "none (client mods mixin into Hud.setTitle / setSubtitle)"
    )]
    fn client_title_received();
}
