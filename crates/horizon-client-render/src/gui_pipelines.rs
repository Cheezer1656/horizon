//! 2D GUI render pipelines mods register (`Hooks::register_gui_render_pipelines`): each pipeline
//! supplies a WGSL fragment file under `assets/<namespace>/shaders/gui/<path>.wgsl` defining
//! `fn gui_fragment(input: GuiPipelineInput) -> vec4<f32>` in linear light, with access to the
//! 64-byte per-draw `params: array<vec4<f32>, 4>` uniform block and optional texture sampling.
use mod_api::{GuiPipelineRef, GuiRenderPipeline, Identifier, PipelineBlend, RenderPipelineError};
use naga::valid::{Capabilities, ValidationFlags, Validator};
use std::sync::OnceLock;

/// Folder under `assets/<namespace>/` containing 2D GUI pipeline WGSL fragment files.
const FOLDER: &str = "shaders/gui";

/// Required WGSL entry helper function defined by a GUI pipeline file.
const FUNCTION: &str = "gui_fragment";

/// Vertex and fragment entry points supplied by Horizon.
pub const VERTEX_ENTRY: &str = "horizon_vs_gui";
pub const FRAGMENT_ENTRY: &str = "horizon_fs_gui";

/// Group 0 matches `HudRenderer::layout`, Group 1 holds the per-draw 64-byte uniform block.
const PRELUDE_TYPES: &str = "\
struct HorizonHudUniform {
    size: vec4<f32>,
    end_portal: array<vec4<f32>, 3>,
}
@group(0) @binding(0) var<uniform> horizon_hud: HorizonHudUniform;
@group(0) @binding(1) var horizon_gui_tex: texture_2d<f32>;
@group(0) @binding(2) var horizon_gui_sampler: sampler;
@group(0) @binding(3) var horizon_glint_tex: texture_2d<f32>;
@group(0) @binding(4) var horizon_glint_sampler: sampler;
@group(0) @binding(5) var horizon_gui_linear_sampler: sampler;
@group(0) @binding(6) var horizon_glint_armor_tex: texture_2d<f32>;
@group(1) @binding(0) var<uniform> params: array<vec4<f32>, 4>;
struct GuiPipelineInput {
    uv: vec2<f32>,
    color: vec4<f32>,
    pos: vec2<f32>,
    viewport: vec2<f32>,
    scale: f32,
    time: f32,
}
";

const TEXTURE_PRELUDE: &str = "\
fn gui_texture(uv: vec2<f32>) -> vec4<f32> {
    let t = textureSample(horizon_gui_tex, horizon_gui_sampler, uv);
    return vec4<f32>(horizon_decode(t.rgb), t.a);
}
fn gui_texture_linear(uv: vec2<f32>) -> vec4<f32> {
    let t = textureSample(horizon_gui_tex, horizon_gui_linear_sampler, uv);
    return vec4<f32>(horizon_decode(t.rgb), t.a);
}
";

const ENTRIES: &str = "
struct HorizonGuiVertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) pos: vec2<f32>,
}
@vertex fn horizon_vs_gui(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) depth: f32,
    @location(4) glint_uv: vec2<f32>,
) -> HorizonGuiVertex {
    let _unused_glint = glint_uv;
    let pixels = pos * horizon_hud.size.z;
    var out: HorizonGuiVertex;
    out.clip = vec4<f32>(
        pixels.x / horizon_hud.size.x * 2.0 - 1.0,
        1.0 - pixels.y / horizon_hud.size.y * 2.0,
        depth,
        1.0,
    );
    out.uv = uv;
    out.color = color;
    out.pos = pos;
    return out;
}
@fragment fn horizon_fs_gui(in: HorizonGuiVertex) -> @location(0) vec4<f32> {
    let input = GuiPipelineInput(
        in.uv,
        horizon_decode_rgba(in.color),
        in.pos,
        horizon_hud.size.xy,
        horizon_hud.size.z,
        horizon_hud.end_portal[2].x,
    );
    let result = gui_fragment(input);
    let coverage = clamp(select(0.0, result.a, result.a > 0.0), 0.0, 1.0);
    return vec4<f32>(horizon_encode(result.rgb), coverage);
}
";

/// Built-in animated `§z` / `TextStyle::chroma` text shader sharing `HudRenderer::layout` +
/// Group 1 uniform block `params[0] = [chroma_size, time_offset, saturation, brightness]`,
/// `params[1] = [forward_sign, speed, gui_time, 0.0]`.
pub const CHROMA_TEXT_WGSL: &str = "\
struct HorizonHudUniform {
    size: vec4<f32>,
    end_portal: array<vec4<f32>, 3>,
}
@group(0) @binding(0) var<uniform> hud: HorizonHudUniform;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;
@group(0) @binding(3) var glint_tex: texture_2d<f32>;
@group(0) @binding(4) var glint_sampler: sampler;
@group(0) @binding(5) var linear_sampler: sampler;
@group(0) @binding(6) var glint_armor_tex: texture_2d<f32>;
@group(1) @binding(0) var<uniform> chroma: array<vec4<f32>, 4>;
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) pos: vec2<f32>,
}
@vertex fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) depth: f32,
    @location(4) glint_uv: vec2<f32>,
) -> Out {
    let _g = glint_uv;
    let pixels = pos * hud.size.z;
    var out: Out;
    out.clip = vec4<f32>(
        pixels.x / hud.size.x * 2.0 - 1.0,
        1.0 - pixels.y / hud.size.y * 2.0,
        depth,
        1.0,
    );
    out.uv = uv;
    out.color = color;
    out.pos = pos;
    return out;
}
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let k = vec4<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
    let p = abs(fract(vec3<f32>(h) + k.xyz) * 6.0 - vec3<f32>(k.w));
    return v * mix(vec3<f32>(k.x), clamp(p - vec3<f32>(k.x), vec3<f32>(0.0), vec3<f32>(1.0)), s);
}
@fragment fn fs_chroma_text(in: Out) -> @location(0) vec4<f32> {
    let tex = textureSample(atlas, atlas_sampler, in.uv);
    let a = tex.a * in.color.a;
    if a < 0.004 { discard; }
    let chroma_size = max(chroma[0].x, 1.0);
    let phase = chroma[0].y + chroma[1].y * chroma[1].z;
    let sat = clamp(chroma[0].z, 0.0, 1.0);
    let val = clamp(chroma[0].w, 0.0, 1.0);
    let dir = select(-1.0, 1.0, chroma[1].x >= 0.0);
    let hue = fract(((in.pos.x - in.pos.y) / chroma_size) * dir - phase);
    let rgb = hsv_to_rgb(hue, sat, val) * tex.rgb * in.color.rgb;
    return vec4<f32>(rgb, a);
}
";

static REGISTERED: OnceLock<Vec<GuiRenderPipeline>> = OnceLock::new();

/// Publishes registered 2D GUI pipelines once at startup before the first resource load.
pub fn register(pipelines: Vec<GuiRenderPipeline>) {
    if REGISTERED.set(pipelines).is_err() {
        log::warn!("GUI render pipelines already registered; keeping the first list");
    }
}

fn registered() -> &'static [GuiRenderPipeline] {
    REGISTERED.get().map_or(&[], Vec::as_slice)
}

/// One validated 2D GUI pipeline built for a resource load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltGuiPipeline {
    pub owner: String,
    pub id: Identifier,
    pub shader: String,
    pub blend: PipelineBlend,
    pub optional: bool,
    pub textured: bool,
}

/// All registered 2D GUI pipelines as built by one resource load.
#[derive(Clone, Debug, Default)]
pub struct GuiPipelines {
    ids: Vec<Identifier>,
    built: Vec<Option<BuiltGuiPipeline>>,
    generation: u64,
    invalid: std::sync::Arc<std::sync::Mutex<Vec<usize>>>,
}

impl GuiPipelines {
    /// Load and validate every registered 2D GUI pipeline from `source`.
    pub fn load(
        source: &crate::resource_source::ResourceSource,
        generation: u64,
    ) -> Result<Self, String> {
        Self::build(registered(), generation, |file| {
            source.read_to_string(file).map_err(|e| e.to_string())
        })
    }

    pub(crate) fn build(
        registered: &[GuiRenderPipeline],
        generation: u64,
        read: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        let mut required = Vec::new();
        let built = registered
            .iter()
            .map(|pipeline| {
                let file = fragment_file(&pipeline.fragment);
                let loaded = read(&file).and_then(|text| compose(&text, pipeline.textured));
                match loaded {
                    Ok(shader) => Some(BuiltGuiPipeline {
                        owner: pipeline.owner().to_owned(),
                        id: pipeline.id.clone(),
                        shader,
                        blend: pipeline.blend,
                        optional: pipeline.optional,
                        textured: pipeline.textured,
                    }),
                    Err(reason) => {
                        let refusal = format!(
                            "gui render pipeline {} from mod {} refused: {file}: {reason}",
                            pipeline.id,
                            pipeline.owner()
                        );
                        if pipeline.optional {
                            log::warn!("Horizon: {refusal}");
                        } else {
                            required.push(format!("required {refusal}"));
                        }
                        None
                    }
                }
            })
            .collect();
        if !required.is_empty() {
            return Err(required.join("; "));
        }
        Ok(Self {
            ids: registered.iter().map(|p| p.id.clone()).collect(),
            built,
            generation,
            invalid: Default::default(),
        })
    }

    pub(crate) fn invalidate(&self, slot: usize) -> bool {
        let mut invalid = self.invalid.lock().unwrap_or_else(|e| e.into_inner());
        let fresh = !invalid.contains(&slot);
        if fresh {
            invalid.push(slot);
        }
        fresh
    }

    pub(crate) fn revalidate(&self, slot: usize) {
        self.invalid
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&s| s != slot);
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn built(&self) -> &[Option<BuiltGuiPipeline>] {
        &self.built
    }

    /// Resolves `id` to a `GuiPipelineRef` for this published generation.
    pub fn resolve(&self, id: &Identifier) -> Result<GuiPipelineRef, RenderPipelineError> {
        let slot = self
            .ids
            .iter()
            .position(|registered| registered == id)
            .ok_or(RenderPipelineError::Unknown)?;
        if self.built[slot].is_none()
            || self
                .invalid
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .contains(&slot)
        {
            return Err(RenderPipelineError::Invalid);
        }
        Ok(mod_api::__private::built::gui_pipeline_ref(
            self.generation,
            slot as u32,
        ))
    }

    /// Validates `handle` against this generation and returns its slot index.
    pub fn slot(&self, handle: GuiPipelineRef) -> Result<u32, RenderPipelineError> {
        use mod_api::__private::game::Fields;
        let fields = handle.fields();
        if fields.generation != self.generation {
            return Err(RenderPipelineError::Stale);
        }
        if self
            .invalid
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&(fields.slot as usize))
        {
            return Err(RenderPipelineError::Invalid);
        }
        match self.built.get(fields.slot as usize) {
            Some(Some(_)) => Ok(fields.slot),
            Some(None) => Err(RenderPipelineError::Invalid),
            None => Err(RenderPipelineError::Unknown),
        }
    }
}

fn fragment_file(fragment: &Identifier) -> String {
    format!(
        "assets/{}/{FOLDER}/{}.wgsl",
        fragment.namespace(),
        fragment.path()
    )
}

fn prelude(textured: bool) -> String {
    format!(
        "{PRELUDE_TYPES}{}{}",
        horizon_shader_api::stages::COLOR_HELPERS,
        if textured { TEXTURE_PRELUDE } else { "" },
    )
}

/// Composes and validates a 2D GUI fragment shader file with Horizon's prelude and entry points.
pub fn compose(text: &str, textured: bool) -> Result<String, String> {
    let prelude = prelude(textured);
    let mut shader = format!("{prelude}{text}\n");
    let module = naga::front::wgsl::parse_str(&shader).map_err(|e| e.message().to_owned())?;
    if !module.overrides.is_empty() {
        return Err("override declarations are not supported".into());
    }
    if !module.entry_points.is_empty() {
        return Err("it declares an entry point; the game supplies both stages".into());
    }
    let has_fn = module
        .functions
        .iter()
        .any(|(_, f)| f.name.as_deref() == Some(FUNCTION));
    if !has_fn {
        return Err(format!(
            "missing `fn {FUNCTION}(input: GuiPipelineInput) -> vec4<f32>`"
        ));
    }
    // Group 0 has 7 fixed bindings + Group 1 has 1 uniform binding (`params`) = 8 total.
    if module
        .global_variables
        .iter()
        .filter(|(_, v)| v.binding.is_some())
        .count()
        != 8
    {
        return Err("it declares a binding; use `params` and `gui_texture`".into());
    }
    shader.push_str(ENTRIES);
    let full = naga::front::wgsl::parse_str(&shader).map_err(|e| e.message().to_owned())?;
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&full)
        .map_err(|e| e.to_string())?;
    Ok(shader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_pipeline_composes_and_validates_sdf_and_textured_shaders() {
        let sdf = r#"
fn gui_fragment(input: GuiPipelineInput) -> vec4<f32> {
    let half_size = params[0].xy * 0.5;
    let radius = params[0].z;
    let d = length(max(abs((input.uv - 0.5) * params[0].xy) - half_size + radius, vec2<f32>(0.0))) - radius;
    let alpha = 1.0 - smoothstep(-params[0].w, params[0].w, d);
    return vec4<f32>(input.color.rgb, input.color.a * alpha);
}
"#;
        let composed = compose(sdf, false).expect("SDF rounded rect shader validates");
        assert!(composed.contains(VERTEX_ENTRY));
        assert!(composed.contains(FRAGMENT_ENTRY));

        let textured = r#"
fn gui_fragment(input: GuiPipelineInput) -> vec4<f32> {
    let tex = gui_texture_linear(input.uv);
    return tex * input.color * params[0];
}
"#;
        compose(textured, true).expect("textured shader validates");

        let chroma_mod = naga::front::wgsl::parse_str(CHROMA_TEXT_WGSL).expect("chroma parses");
        Validator::new(ValidationFlags::all(), Capabilities::default())
            .validate(&chroma_mod)
            .expect("built-in chroma text shader validates");
    }

    #[test]
    fn gui_pipeline_rejects_extra_bindings_and_missing_entry() {
        assert!(compose("fn wrong(x: f32) -> f32 { return x; }", false).is_err());
        let extra_binding = r#"
@group(2) @binding(0) var<uniform> illegal: vec4<f32>;
fn gui_fragment(input: GuiPipelineInput) -> vec4<f32> { return input.color + illegal; }
"#;
        assert!(compose(extra_binding, false).is_err());
    }
}
