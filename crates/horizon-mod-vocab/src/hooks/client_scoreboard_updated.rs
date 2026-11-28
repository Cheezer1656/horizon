//! The `client_scoreboard_updated` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Fired on a logged-in client right after a remote scoreboard packet (`SetObjective`,
    /// `SetDisplayObjective`, `SetScore`, `ResetScore` or `SetPlayerTeam`) updates the client's
    /// local scoreboard. `change` names which kind of packet was applied; read the current sidebar
    /// or team state through `ClientSession::client_scoreboard_sidebar` and
    /// `ClientSession::client_scoreboard_team`. Client-side, on any server (single player's
    /// integrated server included).
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client mods use mixins on ClientPacketListener / Scoreboard)"
    )]
    fn client_scoreboard_updated();
}
