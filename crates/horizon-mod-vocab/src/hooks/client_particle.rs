//! The `client_particle` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A server-sent particle packet (`ClientboundLevelParticlesPacket`) is about to spawn on
    /// the client. Listeners may inspect or mutate `particle`, or set `canceled` (or return
    /// `Flow::Cancel`) to suppress spawning.
    #[hook(
        side = "client",
        contract = "cancel",
        cancellable = true,
        out = "canceled",
        neoforge = "none (client LevelParticles packet interception)"
    )]
    fn client_particle();
}
