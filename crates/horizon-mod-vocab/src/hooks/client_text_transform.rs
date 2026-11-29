//! Global client text transform hook (`client_text_transform`).

pub trait Hooks {
    /// Transform client-rendered text components before measurement, wrapping, and drawing.
    /// Listeners mutate `text` in place. Guarded against re-entrancy.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (global client font text transform)"
    )]
    fn client_text_transform();
}
