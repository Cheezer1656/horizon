use super::*;

/// Per-frame visual render style overrides resolved from `Hooks::entity_render_style`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct ResolvedEntityRenderStyle {
    pub alpha: f32,
    pub tint: Option<u32>,
    pub hide_armor_mask: u8,
    pub hide_cape: bool,
    pub hide_head: bool,
}

impl Default for ResolvedEntityRenderStyle {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            tint: None,
            hide_armor_mask: 0,
            hide_cape: false,
            hide_head: false,
        }
    }
}

impl ResolvedEntityRenderStyle {
    pub(in crate::game) fn has_color_override(self) -> bool {
        self.alpha < 1.0 || self.tint.is_some()
    }
}

impl Game<'_> {
    /// Per-frame visual render style override for a mob, player or armor stand.
    pub(in crate::game) fn native_entity_render_style(
        &self,
        call: mod_api::__private::EntityRenderStyleCall<'_>,
    ) {
        self.fire_entity_render_style(call);
    }

    /// Queries `entity_render_style` with zero overhead when no mod subscribes.
    pub(in crate::game) fn resolve_entity_render_style(
        &self,
        entity_id: u32,
        kind: &str,
    ) -> ResolvedEntityRenderStyle {
        if !mod_api::__private::listened(mod_api::HookId::EntityRenderStyle) {
            return ResolvedEntityRenderStyle::default();
        }
        let mut style = ResolvedEntityRenderStyle::default();
        self.native_entity_render_style(mod_api::__private::EntityRenderStyleCall {
            entity_id,
            kind,
            alpha: &mut style.alpha,
            tint: &mut style.tint,
            hide_armor_mask: &mut style.hide_armor_mask,
            hide_cape: &mut style.hide_cape,
            hide_head: &mut style.hide_head,
        });
        if !style.alpha.is_finite() {
            style.alpha = 1.0;
        } else {
            style.alpha = style.alpha.clamp(0.0, 1.0);
        }
        style.tint = style.tint.map(|rgb| rgb & 0x00FF_FFFF);
        style
    }
}

/// Applies `alpha` and optional `0xRRGGBB` `tint` to ABGR-packed entity vertices.
pub(in crate::game) fn apply_entity_render_style(
    vertices: &mut [horizon_client::mesher::Vertex],
    style: ResolvedEntityRenderStyle,
) {
    if !style.has_color_override() {
        return;
    }
    let alpha_scale = (style.alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    let (tr, tg, tb) = match style.tint {
        Some(rgb) => ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF),
        None => (255, 255, 255),
    };
    for v in vertices {
        let a = ((v.color >> 24) & 0xFF) * alpha_scale / 255;
        let b = ((v.color >> 16) & 0xFF) * tb / 255;
        let g = ((v.color >> 8) & 0xFF) * tg / 255;
        let r = (v.color & 0xFF) * tr / 255;
        v.color = (a << 24) | (b << 16) | (g << 8) | r;
    }
}
