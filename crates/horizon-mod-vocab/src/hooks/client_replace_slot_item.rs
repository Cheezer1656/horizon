//! The `client_replace_slot_item` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Visual-only item replacement when rendering a container slot or its hovered tooltip.
    /// Mutating `stack` changes what is drawn and hovered without altering the underlying
    /// container inventory.
    #[hook(
        side = "client",
        contract = "replace",
        out = "stack",
        neoforge = "none (visual-only container slot item replacement)"
    )]
    fn client_replace_slot_item();
}
