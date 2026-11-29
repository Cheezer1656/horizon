use super::*;

impl Game<'_> {
    /// Incoming server particle (`ClientboundLevelParticlesPacket`); mutate `particle` or set
    /// `canceled` to suppress spawning.
    pub(in crate::game) fn native_client_particle(
        &self,
        particle: &mut ClientParticle,
        canceled: &mut bool,
    ) {
        self.fire_client_particle(particle, canceled);
    }
}
