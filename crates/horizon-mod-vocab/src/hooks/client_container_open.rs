//! The `client_container_open` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A server opened a container menu (`OpenScreen`) on the client with `container_id`,
    /// `menu_kind`, and styled `title`. Set `replace_with_mod_screen` to `Some(mod_id)` to open
    /// that mod's own screen instead of the vanilla container UI while keeping the server
    /// container menu and slot updates active.
    #[hook(
        side = "client",
        contract = "replace",
        out = "replace_with_mod_screen",
        neoforge = "none (client OpenScreen menu notification and custom screen override)"
    )]
    fn client_container_open();
}
