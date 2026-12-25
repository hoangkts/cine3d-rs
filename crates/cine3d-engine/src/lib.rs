pub mod audio;
pub mod grade;
pub mod math;
pub mod pipeline;
pub mod pose;
pub mod presets;
pub mod renderer;
pub mod script;
pub mod sdf;
pub mod web_player;

pub use pipeline::{
    now_unix_secs, probe_tools, render_frame_png, render_frame_png_with_options,
    render_project_final, render_project_final_with_job, render_project_final_with_options,
    render_shot_preview, render_shot_preview_with_options, validate_project_any,
    write_job_status_atomic, FinalRenderReport, FrameRenderReport, RenderJobStatus, RenderOptions,
    ShotPreviewReport, ToolAvailability,
};
pub use pose::{GlbDocument, PoseError, PoseSampler};
pub use renderer::{
    apply_display_grade_rgb24, decode_base64, probe_capabilities, resolve_contained_path,
    sha256_bytes, sha256_file, CapabilitiesReport, EngineStructuredError, FrameContext,
    FrameRenderer, GeometryBuilder, JolteonCpuRenderer, RenderedFrame, SdfRenderer,
    ToolDigestStatus,
};
pub use presets::{
    all_style_presets, export_presets_sql, get_style_recipe, list_style_taxonomy,
    scaffold_short_film, search_style_presets, search_style_presets_filtered, ScaffoldReport,
    StyleFilter, StylePreset, StyleTaxonomy, TaxonomyBucket,
};
pub use web_player::{export_web_cinema, render_web_cinema_html, WebCinemaReport};
