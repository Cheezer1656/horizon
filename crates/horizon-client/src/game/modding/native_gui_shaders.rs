//! 2D GUI custom WGSL pipelines, per-mod runtime RGBA texture pool (closing #4438),
//! animated `§z` chroma text parameters, and global client text replacement rules.
use super::Game;
use horizon_client::hud::{HudBatch, pictures::Picture, rgba};
use horizon_client_render::font::{self, TextReplacementRule};
use mod_api::{
    ChromaTextStyle, ClientTextReplacement, GuiPipelineRef, ModTextureError, ModTextureRef,
    RenderPipelineError,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Maximum width or height (in pixels) of a single runtime mod texture.
pub(in crate::game) const MAX_MOD_TEXTURE_DIM: u32 = 1024;
/// Maximum simultaneously live runtime textures per owning mod.
pub(in crate::game) const MAX_MOD_TEXTURES_PER_MOD: usize = 16;
/// Maximum cumulative RGBA8 pixel bytes per owning mod (4 MiB).
pub(in crate::game) const MAX_MOD_TEXTURE_BYTES_PER_MOD: usize = 4 * 1024 * 1024;

struct TextureEntry {
    owner: String,
    generation: u64,
    bytes: usize,
    picture: Arc<Picture>,
}

/// Per-mod isolated runtime RGBA texture slot pool.
pub(in crate::game) struct ModTexturePool {
    next_generation: u64,
    slots: Vec<Option<TextureEntry>>,
    per_mod_count: HashMap<String, usize>,
    per_mod_bytes: HashMap<String, usize>,
}

impl Default for ModTexturePool {
    fn default() -> Self {
        Self {
            next_generation: 1,
            slots: Vec::new(),
            per_mod_count: HashMap::new(),
            per_mod_bytes: HashMap::new(),
        }
    }
}

impl ModTexturePool {
    fn validate_pixels(width: u32, height: u32, rgba: &[u8]) -> Result<usize, ModTextureError> {
        if width == 0
            || height == 0
            || width > MAX_MOD_TEXTURE_DIM
            || height > MAX_MOD_TEXTURE_DIM
        {
            return Err(ModTextureError::InvalidSize);
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(ModTextureError::InvalidSize)?;
        if rgba.len() != expected {
            return Err(ModTextureError::ByteLengthMismatch);
        }
        Ok(expected)
    }

    pub(in crate::game) fn allocate(
        &mut self,
        owner: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<ModTextureRef, ModTextureError> {
        let bytes = Self::validate_pixels(width, height, rgba)?;
        let count = self.per_mod_count.get(owner).copied().unwrap_or(0);
        if count >= MAX_MOD_TEXTURES_PER_MOD {
            return Err(ModTextureError::TooManyTextures);
        }
        let used_bytes = self.per_mod_bytes.get(owner).copied().unwrap_or(0);
        if used_bytes.saturating_add(bytes) > MAX_MOD_TEXTURE_BYTES_PER_MOD {
            return Err(ModTextureError::OverPixelBudget);
        }
        let generation = self.next_generation;
        self.next_generation = self.next_generation.saturating_add(1).max(1);
        let picture = Picture::from_rgba(width, height, rgba.to_vec(), false, true);
        let entry = TextureEntry {
            owner: owner.to_owned(),
            generation,
            bytes,
            picture,
        };
        let slot = if let Some(idx) = self.slots.iter().position(Option::is_none) {
            self.slots[idx] = Some(entry);
            idx as u32
        } else {
            let idx = self.slots.len() as u32;
            self.slots.push(Some(entry));
            idx
        };
        *self.per_mod_count.entry(owner.to_owned()).or_insert(0) += 1;
        *self.per_mod_bytes.entry(owner.to_owned()).or_insert(0) += bytes;
        Ok(mod_api::__private::built::mod_texture_ref(generation, slot))
    }

    pub(in crate::game) fn update(
        &mut self,
        owner: &str,
        handle: ModTextureRef,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), ModTextureError> {
        use mod_api::__private::game::Fields;
        let fields = handle.fields();
        let bytes = Self::validate_pixels(width, height, rgba)?;
        let slot = self
            .slots
            .get_mut(fields.slot as usize)
            .ok_or(ModTextureError::Unknown)?;
        let entry = slot.as_mut().ok_or(ModTextureError::Stale)?;
        if entry.generation != fields.generation || entry.owner != owner {
            return Err(ModTextureError::Stale);
        }
        let used = self.per_mod_bytes.get(owner).copied().unwrap_or(0);
        let new_total = used.saturating_sub(entry.bytes).saturating_add(bytes);
        if new_total > MAX_MOD_TEXTURE_BYTES_PER_MOD {
            return Err(ModTextureError::OverPixelBudget);
        }
        entry.picture = Picture::from_rgba(width, height, rgba.to_vec(), false, true);
        entry.bytes = bytes;
        self.per_mod_bytes.insert(owner.to_owned(), new_total);
        Ok(())
    }

    pub(in crate::game) fn free(&mut self, owner: &str, handle: ModTextureRef) -> bool {
        use mod_api::__private::game::Fields;
        let fields = handle.fields();
        let Some(slot) = self.slots.get_mut(fields.slot as usize) else {
            return false;
        };
        let matches = slot
            .as_ref()
            .is_some_and(|e| e.generation == fields.generation && e.owner == owner);
        if !matches {
            return false;
        }
        let Some(removed) = slot.take() else {
            return false;
        };
        if let Some(c) = self.per_mod_count.get_mut(&removed.owner) {
            *c = c.saturating_sub(1);
        }
        if let Some(b) = self.per_mod_bytes.get_mut(&removed.owner) {
            *b = b.saturating_sub(removed.bytes);
        }
        true
    }

    pub(in crate::game) fn get(&self, handle: ModTextureRef) -> Option<Arc<Picture>> {
        use mod_api::__private::game::Fields;
        let fields = handle.fields();
        let entry = self.slots.get(fields.slot as usize)?.as_ref()?;
        (entry.generation == fields.generation).then(|| Arc::clone(&entry.picture))
    }
}

fn calling_mod_owner() -> &'static str {
    mod_api::content::crash::current_native_mod().unwrap_or("__default__")
}

impl Game<'_> {
    pub(in crate::game) fn allocate_mod_texture(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<ModTextureRef, ModTextureError> {
        self.mod_textures
            .allocate(calling_mod_owner(), width, height, rgba)
    }

    pub(in crate::game) fn update_mod_texture(
        &mut self,
        handle: ModTextureRef,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), ModTextureError> {
        self.mod_textures
            .update(calling_mod_owner(), handle, width, height, rgba)
    }

    pub(in crate::game) fn free_mod_texture(&mut self, handle: ModTextureRef) -> bool {
        self.mod_textures.free(calling_mod_owner(), handle)
    }

    pub(in crate::game) fn set_chroma_text_style(&mut self, style: ChromaTextStyle) {
        self.chroma_text_style = style;
        horizon_client_core::text::set_chroma_legacy_enabled(style.enabled);
    }

    pub(in crate::game) fn set_text_replacements(&mut self, rules: &[ClientTextReplacement]) {
        font::set_text_replacements(
            rules
                .iter()
                .map(|r| TextReplacementRule {
                    from: r.from.clone(),
                    to: r.to.clone(),
                    case_sensitive: r.case_sensitive,
                })
                .collect(),
        );
    }

    /// Populates `batch.chroma_uniform` from the active `ChromaTextStyle` and smooth game time.
    pub(in crate::game) fn sync_hud_chroma_uniform(&self, batch: &mut HudBatch) {
        let s = self.chroma_text_style;
        let gui_time =
            ((self.world.game_time.rem_euclid(72_000) as f64 + self.clock.fraction()) / 20.0) as f32;
        batch.chroma_uniform = [
            if s.chroma_size.is_finite() {
                s.chroma_size.max(1.0)
            } else {
                30.0
            },
            if s.time_offset.is_finite() {
                s.time_offset
            } else {
                0.0
            },
            if s.saturation.is_finite() {
                s.saturation.clamp(0.0, 1.0)
            } else {
                0.75
            },
            if s.brightness.is_finite() {
                s.brightness.clamp(0.0, 1.0)
            } else {
                1.0
            },
            if s.forward { 1.0 } else { -1.0 },
            if s.speed.is_finite() { s.speed } else { 0.25 },
            gui_time,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ];
    }

    pub(in crate::game) fn native_mod_texture(
        &self,
        batch: &mut HudBatch,
        texture: ModTextureRef,
        src: [f32; 4],
        dst: [f32; 4],
        tint: Option<u32>,
    ) -> bool {
        let Some(picture) = self.mod_textures.get(texture) else {
            return false;
        };
        if !src.iter().chain(&dst).all(|v| v.is_finite()) {
            return false;
        }
        let [a, r, g, b] = tint.unwrap_or(u32::MAX).to_be_bytes();
        batch.picture_arc(picture, src, dst, rgba(r, g, b, a));
        true
    }

    pub(in crate::game) fn native_pipeline_rect(
        &self,
        batch: &mut HudBatch,
        pipeline: GuiPipelineRef,
        rect: [f32; 4],
        uv: [f32; 4],
        argb: u32,
        uniforms: [f32; 16],
    ) -> Result<(), RenderPipelineError> {
        let slot = self.pack.render.gui_pipelines.slot(pipeline)?;
        if !rect
            .iter()
            .chain(&uv)
            .chain(&uniforms)
            .all(|v| v.is_finite())
        {
            return Ok(());
        }
        let [a, r, g, b] = argb.to_be_bytes();
        batch.gui_pipeline_rect(slot, rect, uv, rgba(r, g, b, a), uniforms, None);
        Ok(())
    }

    pub(in crate::game) fn native_pipeline_textured_rect(
        &self,
        batch: &mut HudBatch,
        pipeline: GuiPipelineRef,
        texture: ModTextureRef,
        rect: [f32; 4],
        uv: [f32; 4],
        argb: u32,
        uniforms: [f32; 16],
    ) -> Result<(), RenderPipelineError> {
        let slot = self.pack.render.gui_pipelines.slot(pipeline)?;
        let Some(picture) = self.mod_textures.get(texture) else {
            return Err(RenderPipelineError::Invalid);
        };
        if !rect
            .iter()
            .chain(&uv)
            .chain(&uniforms)
            .all(|v| v.is_finite())
        {
            return Ok(());
        }
        let [a, r, g, b] = argb.to_be_bytes();
        batch.gui_pipeline_rect(slot, rect, uv, rgba(r, g, b, a), uniforms, Some(picture));
        Ok(())
    }

    pub(in crate::game) fn native_pipeline_sprite_rect(
        &self,
        batch: &mut HudBatch,
        pipeline: GuiPipelineRef,
        sprite: &str,
        rect: [f32; 4],
        uv: [f32; 4],
        argb: u32,
        uniforms: [f32; 16],
    ) -> Result<(), RenderPipelineError> {
        let slot = self.pack.render.gui_pipelines.slot(pipeline)?;
        let Some(r) = self.gui.atlas.sprites.get(sprite).copied() else {
            return Err(RenderPipelineError::Invalid);
        };
        if !rect
            .iter()
            .chain(&uv)
            .chain(&uniforms)
            .all(|v| v.is_finite())
        {
            return Ok(());
        }
        let mapped_uv = [
            r.u0 + uv[0] * (r.u1 - r.u0),
            r.v0 + uv[1] * (r.v1 - r.v0),
            r.u0 + uv[2] * (r.u1 - r.u0),
            r.v0 + uv[3] * (r.v1 - r.v0),
        ];
        let [a, red, green, blue] = argb.to_be_bytes();
        batch.gui_pipeline_rect(
            slot,
            rect,
            mapped_uv,
            rgba(red, green, blue, a),
            uniforms,
            None,
        );
        Ok(())
    }
}

#[cfg(test)]
mod gui_shader_texture_tests {
    use super::*;

    #[test]
    fn mod_texture_pool_enforces_per_mod_limits_and_isolation() {
        let mut pool = ModTexturePool::default();
        let px_4x4 = vec![255u8; 4 * 4 * 4];
        // Invalid dimensions and mismatched byte lengths are refused.
        assert_eq!(
            pool.allocate("mod_a", 0, 4, &[]),
            Err(ModTextureError::InvalidSize)
        );
        assert_eq!(
            pool.allocate("mod_a", 1025, 1, &vec![0u8; 1025 * 4]),
            Err(ModTextureError::InvalidSize)
        );
        assert_eq!(
            pool.allocate("mod_a", 4, 4, &[0u8; 8]),
            Err(ModTextureError::ByteLengthMismatch)
        );

        // Allocate up to 16 textures for mod_a.
        let mut handles = Vec::new();
        for _ in 0..MAX_MOD_TEXTURES_PER_MOD {
            handles.push(pool.allocate("mod_a", 4, 4, &px_4x4).unwrap());
        }
        assert_eq!(
            pool.allocate("mod_a", 4, 4, &px_4x4),
            Err(ModTextureError::TooManyTextures)
        );
        // mod_b has its own isolated quota and cannot mutate or free mod_a's handle.
        assert_eq!(
            pool.update("mod_b", handles[0], 4, 4, &px_4x4),
            Err(ModTextureError::Stale)
        );
        assert!(!pool.free("mod_b", handles[0]));
        let b_big = pool
            .allocate("mod_b", 1024, 1024, &vec![0u8; 1024 * 1024 * 4])
            .unwrap();
        // 1024x1024x4 == 4 MiB exact cap; any additional bytes for mod_b are refused.
        assert_eq!(
            pool.allocate("mod_b", 1, 1, &[0u8; 4]),
            Err(ModTextureError::OverPixelBudget)
        );
        // Freeing reclaims slots & budget and invalidates the old handle.
        assert!(pool.free("mod_b", b_big));
        assert!(pool.get(b_big).is_none());
        assert!(pool.allocate("mod_b", 4, 4, &px_4x4).is_ok());

        let old_id = pool.get(handles[0]).unwrap().id();
        pool.update("mod_a", handles[0], 4, 4, &vec![128u8; 64])
            .unwrap();
        assert_ne!(pool.get(handles[0]).unwrap().id(), old_id);
    }

    #[test]
    fn text_replacements_and_chroma_legacy_flag_apply_cleanly() {
        font::set_text_replacements(vec![TextReplacementRule {
            from: "Hyperion".into(),
            to: "§zWither Blade".into(),
            case_sensitive: false,
        }]);
        horizon_client_core::text::set_chroma_legacy_enabled(true);

        let src = horizon_client_core::text::Text::literal("My hyperion rocks");
        let transformed = font::apply_text_transforms(&src);
        assert_eq!(transformed.plain(), "My Wither Blade rocks");
        assert!(
            transformed
                .spans
                .iter()
                .any(|s| s.text.contains("Wither Blade") && s.style.chroma == Some(true))
        );

        // Clean up global test state so other unit tests see vanilla defaults.
        font::set_text_replacements(Vec::new());
        horizon_client_core::text::set_chroma_legacy_enabled(false);
    }
}
