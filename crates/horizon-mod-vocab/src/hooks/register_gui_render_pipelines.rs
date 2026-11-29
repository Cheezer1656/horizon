//! Client 2D GUI render pipeline registration.

pub trait Hooks {
    /// Register custom 2D GUI WGSL fragment pipelines once at client startup. Push each
    /// [`GuiRenderPipeline`] into `event.pipelines`. Resolve handles via
    /// `host.render_assets().gui_render_pipeline(&id)` in `client_setup` and
    /// `client_resources_reloaded`, then draw with `DrawContext::pipeline_rect` /
    /// `pipeline_textured_rect` / `pipeline_sprite_rect`.
    #[hook(
        side = "client",
        contract = "collect",
        out = "pipelines",
        collect_validator = "crate::client::gui_pipeline::validate_gui_render_pipelines",
        context = "registration",
        neoforge = "RegisterRenderPipelinesEvent (2D GUI)"
    )]
    fn register_gui_render_pipelines();
}
