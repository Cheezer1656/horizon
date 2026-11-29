//! 2D GUI custom WGSL pipelines, per-mod runtime RGBA texture handles, chroma text parameters,
//! and global client text replacement rules.
use crate::{Identifier, PipelineBlend};

/// A 2D GUI render pipeline registered by `Hooks::register_gui_render_pipelines`: a WGSL
/// fragment shader under `assets/<namespace>/shaders/gui/<path>.wgsl` and its blend mode.
/// The fragment shader defines `fn gui_fragment(input: GuiPipelineInput) -> vec4<f32>` in
/// linear light and may read the 64-byte `params: array<vec4<f32>, 4>` uniform block as well
/// as `gui_texture(uv)` / `gui_texture_linear(uv)`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct GuiRenderPipeline {
    owner: String,
    /// The pipeline's id (`mymod:rounded_rect`), in a namespace the mod owns.
    pub id: Identifier,
    /// The fragment shader (`mymod:rounded_rect` -> `assets/mymod/shaders/gui/rounded_rect.wgsl`).
    pub fragment: Identifier,
    /// How the shader's linear-light output joins the HUD target.
    pub blend: PipelineBlend,
    /// Whether a resource load may continue if this pipeline fails to build.
    pub optional: bool,
    /// Whether the shader samples a texture via `gui_texture(uv)` / `gui_texture_linear(uv)`.
    pub textured: bool,
}

impl GuiRenderPipeline {
    /// Describe a required 2D GUI render pipeline.
    pub fn new(id: Identifier, fragment: Identifier, blend: PipelineBlend) -> Self {
        Self {
            owner: String::new(),
            id,
            fragment,
            blend,
            optional: false,
            textured: false,
        }
    }

    /// The owning mod, assigned by the host after registration.
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// Allow resource loading to continue if this pipeline fails to build.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// Expose `gui_texture(uv)` and `gui_texture_linear(uv)` sampling helpers to the shader.
    pub fn textured(mut self) -> Self {
        self.textured = true;
        self
    }
}

/// Handle to a built 2D GUI render pipeline resolved via `RenderAssets::gui_render_pipeline`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GuiPipelineRef(pub(crate) u64, pub(crate) u32);

impl GuiPipelineRef {
    pub(crate) fn from_parts(generation: u64, slot: u32) -> Result<Self, &'static str> {
        if generation == 0 {
            return Err("unpublished gui pipeline generation");
        }
        Ok(Self(generation, slot))
    }
}

/// Handle to a per-mod runtime RGBA texture allocated via `ClientHost::allocate_mod_texture`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModTextureRef(pub(crate) u64, pub(crate) u32);

impl ModTextureRef {
    pub(crate) fn from_parts(generation: u64, slot: u32) -> Result<Self, &'static str> {
        if generation == 0 {
            return Err("unpublished mod texture generation");
        }
        Ok(Self(generation, slot))
    }
}

/// Why allocating or updating a per-mod runtime RGBA texture failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum ModTextureError {
    /// Width or height is zero or exceeds the 1024 x 1024 per-texture cap.
    InvalidSize,
    /// `rgba.len()` does not equal `width * height * 4`.
    ByteLengthMismatch,
    /// The caller already holds the maximum of 16 runtime textures.
    TooManyTextures,
    /// The caller's runtime textures would exceed the 4 MiB pixel budget.
    OverPixelBudget,
    /// The handle does not identify a live texture.
    Unknown,
    /// The handle belongs to a freed or superseded texture slot.
    Stale,
    /// No client renderer/context is available here.
    Unavailable,
}

/// Configuration for animated `§z` / `TextStyle::chroma` text rendering across all GUI text.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ChromaTextStyle {
    /// Enables `§z` legacy formatting codes and animated chroma rendering.
    pub enabled: bool,
    /// Wavelength of the diagonal rainbow sweep in GUI pixels (default 30.0).
    pub chroma_size: f32,
    /// Phase offset in `[0.0, 1.0)` added to the animated wave.
    pub time_offset: f32,
    /// HSV saturation in `[0.0, 1.0]` (default 0.75).
    pub saturation: f32,
    /// HSV value/brightness in `[0.0, 1.0]` (default 1.0).
    pub brightness: f32,
    /// Cycles-per-second animation speed when driven by the renderer clock (default 0.25).
    pub speed: f32,
    /// Forward diagonal sweep when true, reversed when false.
    pub forward: bool,
}

impl Default for ChromaTextStyle {
    fn default() -> Self {
        Self {
            enabled: false,
            chroma_size: 30.0,
            time_offset: 0.0,
            saturation: 0.75,
            brightness: 1.0,
            speed: 0.25,
            forward: true,
        }
    }
}

/// A lightweight client-side global text replacement rule applied during font measurement,
/// splitting, and rendering (`ClientHost::set_text_replacements`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct ClientTextReplacement {
    /// Non-empty substring to replace.
    pub from: String,
    /// Replacement text (may contain legacy `§` codes).
    pub to: String,
    /// Whether matching is case-sensitive.
    pub case_sensitive: bool,
}

impl ClientTextReplacement {
    /// Creates a new replacement rule.
    pub fn new(from: impl Into<String>, to: impl Into<String>, case_sensitive: bool) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            case_sensitive,
        }
    }
}

/// Validates registrations pushed in `register_gui_render_pipelines`.
pub(crate) fn validate_gui_render_pipelines(
    owner: &str,
    previous: &[GuiRenderPipeline],
    pipelines: &mut Vec<GuiRenderPipeline>,
) {
    let added = pipelines.split_off(previous.len().min(pipelines.len()));
    for mut pipeline in added {
        let refusal = if !crate::parts::owns_namespace(owner, pipeline.id.namespace()) {
            Some("its id is outside the mod's namespaces")
        } else if pipelines.iter().any(|kept| kept.id == pipeline.id) {
            Some("an earlier registration has that id")
        } else {
            None
        };
        match refusal {
            Some(reason) => log::warn!(
                "register_gui_render_pipelines: mod {owner}: pipeline {} refused: {reason}",
                pipeline.id
            ),
            None => {
                pipeline.owner = owner.to_owned();
                pipelines.push(pipeline);
            }
        }
    }
}
