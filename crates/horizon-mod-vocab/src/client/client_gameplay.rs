//! Client gameplay event types: incoming particles and container customization.

/// A server-sent world particle received by the client (`ClientboundLevelParticlesPacket`).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientParticle {
    /// Namespaced particle type id (e.g. `"minecraft:crit"`, `"minecraft:dust"`).
    pub id: String,
    /// World spawn center `[x, y, z]`.
    pub pos: [f64; 3],
    /// Per-axis spread offset `[dx, dy, dz]` (or velocity when `count == 0`).
    pub offset: [f32; 3],
    /// Per-axis max speed `[sx, sy, sz]`.
    pub speed: [f32; 3],
    /// Particle count (`0` spawns one particle with velocity `offset * speed`).
    pub count: i32,
    /// Whether the packet overrides the client's 32-block distance limiter.
    pub override_limiter: bool,
    /// Whether the packet bypasses the Particles graphics option.
    pub always_show: bool,
    /// Optional packed ARGB color (`Dust`, `EntityEffect`, `TintedLeaves`, `DustColorTransition`).
    pub color: Option<u32>,
    /// Optional scale / power scalar (`Dust`, `DustColorTransition`, `SculkCharge`, etc.).
    pub scale: Option<f32>,
}

impl ClientParticle {
    /// Creates a minimal client particle descriptor at `pos`.
    pub fn new(id: impl Into<String>, pos: [f64; 3]) -> Self {
        Self {
            id: id.into(),
            pos,
            offset: [0.0; 3],
            speed: [0.0; 3],
            count: 1,
            override_limiter: false,
            always_show: false,
            color: None,
            scale: None,
        }
    }
}
