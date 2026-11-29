//! The `entity_render_style` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Visual-only per-frame render overrides for a mob, player or armor stand drawn on the
    /// client:
    /// - `alpha`: opacity multiplier in `0.0..=1.0` (starts at `1.0`).
    /// - `tint`: optional `0xRRGGBB` colour tint multiplied into emitted entity vertices.
    /// - `hide_armor_mask`: bitmask hiding worn armour slots (`1` = head, `2` = chest,
    ///   `4` = legs, `8` = feet).
    /// - `hide_cape`: suppresses player cape rendering when `true`.
    /// - `hide_head`: suppresses custom head/skull layer rendering when `true`.
    /// Changes only what this client draws. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (client mods mixin LivingEntityRenderer / HumanoidArmorLayer / CapeLayer)"
    )]
    fn entity_render_style(
        entity_id: u32,
        kind: &str,
        alpha: &mut f32,
        tint: &mut Option<u32>,
        hide_armor_mask: &mut u8,
        hide_cape: &mut bool,
        hide_head: &mut bool,
    );
}
