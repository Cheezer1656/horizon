//! The `client_tab_completion` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The chat input computed local or server tab-completion suggestions for `input` over byte
    /// range `range`. Client mods may add to, reorder, or filter `suggestions`.
    #[hook(
        side = "client",
        contract = "collect",
        out = "suggestions",
        neoforge = "none (client chat tab-completion customization)"
    )]
    fn client_tab_completion();
}
