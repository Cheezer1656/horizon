//! The `client_block_update` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client applied a server block update (`BlockUpdate` or `SectionBlocksUpdate`) at `pos`,
    /// replacing `old` with `new`.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (client BlockUpdate / SectionBlocksUpdate notice)"
    )]
    fn client_block_update();
}
