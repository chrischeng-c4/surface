use surface_app::View;
use surface_material::{ProgressIndicatorOptions, ProgressShape, ProgressState, Theme};

pub fn upload_progress<M>(elapsed_ms: f64, reduced_motion: bool) -> View<M> {
    let theme = Theme::light();
    let options = ProgressIndicatorOptions {
        id: "upload",
        name: "Uploading photos",
        state: ProgressState::Indeterminate,
        shape: ProgressShape::Flat,
        elapsed_ms,
        reduced_motion,
    };
    //@ options
    //@ call
    theme.linear_progress_indicator(
        options,
        240.,
        surface_material::shape::LayoutDirection::LeftToRight,
    )
}
