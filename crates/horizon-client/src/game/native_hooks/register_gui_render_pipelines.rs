use super::*;

impl Game<'_> {
    /// Collect 2D GUI render pipelines once at client startup, before the first resource load.
    pub(in crate::game) fn native_register_gui_render_pipelines(
        context: &mod_api::RegistrationContext,
        pipelines: &mut Vec<mod_api::GuiRenderPipeline>,
    ) {
        Self::fire_register_gui_render_pipelines(context, pipelines);
    }
}
