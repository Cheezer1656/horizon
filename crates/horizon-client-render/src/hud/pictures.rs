//! On-demand GUI pictures. The atlas keeps weak references; only a frame and
//! the renderer keep decoded pixels/textures alive, so leaving the screen frees both.
use super::*;
use std::sync::{
    Weak,
    atomic::{AtomicU64, Ordering},
};

pub struct Picture {
    pub(super) id: u64,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: Vec<u8>,
    pub(super) flags: TextureFlags,
}

static NEXT_PICTURE_ID: AtomicU64 = AtomicU64::new(1);

impl Picture {
    /// Creates an on-demand runtime RGBA8 picture with a unique monotonic id for GPU caching.
    pub fn from_rgba(
        width: u32,
        height: u32,
        pixels: Vec<u8>,
        linear: bool,
        clamp: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_PICTURE_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels,
            flags: TextureFlags {
                blur: linear,
                clamp,
            },
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }
}

#[derive(Default)]
pub(super) struct Cache {
    roots: Vec<crate::resource_source::ResourceSource>,
    entries: HashMap<String, Option<Weak<Picture>>>,
}

impl Cache {
    pub(super) fn new(
        root: &crate::resource_source::ResourceSource,
        defaults: &crate::resource_source::ResourceSource,
    ) -> Self {
        Self {
            roots: vec![root.clone(), defaults.clone()],
            entries: HashMap::new(),
        }
    }
    fn get(&mut self, name: &str) -> Option<Arc<Picture>> {
        if let Some(cached) = self.entries.get(name) {
            let weak = cached.as_ref()?;
            if let Some(image) = weak.upgrade() {
                return Some(image);
            }
        }
        let image = self
            .roots
            .iter()
            .find_map(|root| {
                let path = crate::atlas_sources::texture_resource(name, "textures");
                let image = decode_resource(root, &path).ok()?;
                let flags = root
                    .read_to_string(&format!("{path}.mcmeta"))
                    .ok()
                    .as_deref()
                    .and_then(TextureFlags::from_mcmeta)
                    .unwrap_or_default();
                Some((image, flags))
            })
            .map(|((width, height, pixels), flags)| {
                Arc::new(Picture {
                    id: NEXT_PICTURE_ID.fetch_add(1, Ordering::Relaxed),
                    width,
                    height,
                    pixels,
                    flags,
                })
            });
        self.entries
            .insert(name.into(), image.as_ref().map(Arc::downgrade));
        image
    }
}

impl HudBatch {
    /// Draw a full GUI picture at its exact place in the HUD's ordered runs.
    pub fn picture(
        &mut self,
        atlas: &HudAtlas,
        name: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tint: u32,
    ) {
        let Some(picture) = atlas.pictures.lock().unwrap().get(name) else {
            return;
        };
        let start = self.vertices.len();
        self.rect_uv(
            x,
            y,
            w,
            h,
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: picture.width,
                h: picture.height,
            },
            tint,
        );
        self.blend_since(start, Blend::Picture(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
    }

    /// Draw a sub-rectangle `src` (`[x, y, w, h]` texels) of a runtime `Picture` into `dst`
    /// (`[x, y, w, h]` GUI pixels), multiplied by `tint`.
    pub fn picture_arc(&mut self, picture: Arc<Picture>, src: [f32; 4], dst: [f32; 4], tint: u32) {
        let (pw, ph) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
        let u0 = src[0] / pw;
        let v0 = src[1] / ph;
        let u1 = (src[0] + src[2]) / pw;
        let v1 = (src[1] + src[3]) / ph;
        let start = self.vertices.len();
        self.rect_uv(
            dst[0],
            dst[1],
            dst[2],
            dst[3],
            Rect {
                u0,
                v0,
                u1,
                v1,
                w: picture.width,
                h: picture.height,
            },
            tint,
        );
        self.blend_since(start, Blend::Picture(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
    }

    /// `GuiGraphicsExtractor.blit(GUI_TEXTURED, texture, x, y, u, v, w, h, tw, th)`. `native`
    /// draws it from the atlas. When the packs replace `core/position_tex_color`, vanilla's one
    /// quad follows (UVs `u / tw` to `(u + w) / tw`, the texture repeating), which the renderer
    /// draws with that shader and `texture` alone instead of `native`'s.
    #[allow(clippy::too_many_arguments)]
    pub fn pack_blit(
        &mut self,
        atlas: &HudAtlas,
        texture: &str,
        [x, y, w, h]: [f32; 4],
        [u, v]: [f32; 2],
        [tw, th]: [f32; 2],
        color: u32,
        native: impl FnOnce(&mut Self),
    ) {
        let start = self.vertices.len();
        native(self);
        if atlas.blit_shader.is_none() || w <= 0.0 || h <= 0.0 {
            return;
        }
        let Some(picture) = atlas.pictures.lock().unwrap().get(texture) else {
            return;
        };
        self.blend_since(start, Blend::PackBlitNative(picture.id));
        let start = self.vertices.len();
        self.quad(
            [[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
            [
                [u / tw, v / th],
                [(u + w) / tw, v / th],
                [(u + w) / tw, (v + h) / th],
                [u / tw, (v + h) / th],
            ],
            color,
        );
        self.blend_since(start, Blend::PackBlit(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
    }
}

impl HudRenderer {
    pub(super) fn draw_picture(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        id: u64,
        range: std::ops::Range<u32>,
        coverage: bool,
    ) {
        if let Some((_, group)) = self.pictures.get(&id) {
            pass.set_bind_group(0, group, &[]);
            pass.set_pipeline(self.pipeline.get(coverage));
            pass.draw(range, 0..1);
            pass.set_bind_group(0, &self.group, &[]);
        }
    }

    pub(super) fn prepare_pictures(
        &mut self,
        device: &wgpu::Device,
        uploads: &mut crate::gfx::upload::Uploads,
        encoder: &mut wgpu::CommandEncoder,
        batch: &HudBatch,
    ) {
        self.pictures
            .retain(|id, _| batch.pictures.iter().any(|p| p.id == *id));
        self.pack_blit_groups
            .retain(|id, _| batch.pictures.iter().any(|p| p.id == *id));
        for picture in &batch.pictures {
            if picture.width > device.limits().max_texture_dimension_2d
                || picture.height > device.limits().max_texture_dimension_2d
            {
                continue;
            }
            self.pictures.entry(picture.id).or_insert_with(|| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("GUI picture"),
                    size: wgpu::Extent3d {
                        width: picture.width,
                        height: picture.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                uploads.texture(
                    encoder,
                    texture.as_image_copy(),
                    picture.width,
                    picture.height,
                    &picture.pixels,
                );
                let view = texture.create_view(&Default::default());
                let filter = if picture.flags.blur {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                };
                let address = if picture.flags.clamp {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                };
                let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                    mag_filter: filter,
                    min_filter: filter,
                    address_mode_u: address,
                    address_mode_v: address,
                    ..Default::default()
                });
                if let Some(pack) = &self.pack_blit {
                    self.pack_blit_groups
                        .insert(picture.id, pack.texture_group(device, &view, &sampler));
                }
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("GUI picture"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                        },
                    ],
                });
                (picture.clone(), group)
            });
        }
    }
}

#[cfg(test)]
mod tests;
