use clap::{Parser, Subcommand, ValueEnum};
use cine3d_engine::{
    export_presets_sql, export_web_cinema, get_style_recipe, list_style_taxonomy,
    probe_capabilities, probe_tools, render_frame_png_with_options,
    render_project_final_with_options, render_shot_preview_with_options, scaffold_short_film,
    search_style_presets_filtered, validate_project_any, RenderOptions, StyleFilter,
};
use cine3d_schema::{export_json_schemas, export_json_schemas_v2, RenderProfile};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliProfile {
    Fast,
    Pt,
}

impl From<CliProfile> for RenderProfile {
    fn from(value: CliProfile) -> Self {
        match value {
            CliProfile::Fast => RenderProfile::Fast,
            CliProfile::Pt => RenderProfile::Pt,
        }
    }
}

#[derive(Parser)]
#[command(
    name = "cine3d",
    version,
    about = "Cine3D Standalone Rust Cinema Engine — 635 Styles + JSON 3 lớp + Rhai 80/20 + Night Shift optical grade"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Search and filter across all 635 styles (630 cpp-3d-styles + 5 DAU)
    Presets {
        #[arg(default_value = "")]
        query: String,
        #[arg(long)]
        family: Option<String>,
        #[arg(long)]
        mood: Option<String>,
        #[arg(long)]
        light: Option<String>,
        #[arg(long)]
        classic: bool,
        #[arg(long, default_value_t = 8)]
        limit: usize,
        #[arg(long)]
        sql: bool,
    },
    /// Show the complete recipe, FilmGrade, Rhai hint, and prompt template for one style (e.g. 503, #503, 126c)
    Show { key: String },
    /// List full taxonomy across all 635 embedded styles
    Taxonomy,
    /// Scaffold a standalone multi-shot short film project (cut.json + scene.json + score.json)
    InitFilm {
        project_dir: PathBuf,
        #[arg(long, default_value = "503")]
        style: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long, default_value_t = 3)]
        shots: u32,
        #[arg(long, default_value_t = 24)]
        fps: u32,
    },
    /// Export JSON Schemas for cut.json, scene.json, score.json, and film.json (v2)
    Schemas,
    /// Validate film.json (v2) or cut.json + scene.json + score.json + Rhai expressions (v1)
    Validate { project_dir: PathBuf },
    /// Render a single frame PNG for visual inspection (accepts v2 film.json or v1 project dir)
    RenderFrame {
        project_dir: PathBuf,
        #[arg(long)]
        shot: String,
        #[arg(long, default_value_t = 0)]
        frame: u32,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long)]
        revision: Option<String>,
        #[arg(long, value_enum)]
        profile: Option<CliProfile>,
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Render all or N preview frames + 48kHz stereo WAV (+ preview MP4 if ffmpeg exists)
    RenderShot {
        project_dir: PathBuf,
        #[arg(long)]
        shot: String,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        max_frames: Option<u32>,
        #[arg(long)]
        revision: Option<String>,
        #[arg(long, value_enum)]
        profile: Option<CliProfile>,
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Export an on-demand HTML player with native MP4 and offline WebGL2 preview
    ExportWeb {
        project_dir: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Render all shots in film.json/cut.json and score.wav (+ final.mp4 if ffmpeg exists)
    RenderFinal {
        project_dir: PathBuf,
        #[arg(long)]
        width: Option<u32>,
        #[arg(long)]
        job_file: Option<PathBuf>,
        #[arg(long)]
        revision: Option<String>,
        #[arg(long, value_enum)]
        profile: Option<CliProfile>,
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Check ffmpeg/ffprobe availability
    Tools,
    /// Report engine/schema versions, tool availability + SHA-256 digests, backends, and profiles
    Capabilities,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Presets {
            query,
            family,
            mood,
            light,
            classic,
            limit,
            sql,
        } => {
            if sql {
                println!("{}", export_presets_sql());
            } else {
                let list = search_style_presets_filtered(&StyleFilter {
                    query: if query.trim().is_empty() {
                        None
                    } else {
                        Some(query)
                    },
                    family,
                    mood,
                    light,
                    classic_only: classic,
                    limit,
                    ..Default::default()
                });
                println!("{}", serde_json::to_string_pretty(&list)?);
            }
        }
        Commands::Show { key } => match get_style_recipe(&key) {
            Some(recipe) => println!("{}", serde_json::to_string_pretty(&recipe)?),
            None => {
                eprintln!("Style recipe not found for '{key}'");
                std::process::exit(1);
            }
        },
        Commands::Taxonomy => {
            println!("{}", serde_json::to_string_pretty(&list_style_taxonomy())?);
        }
        Commands::InitFilm {
            project_dir,
            style,
            title,
            shots,
            fps,
        } => {
            let report = scaffold_short_film(&project_dir, &style, title.as_deref(), shots, fps)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::Schemas => {
            let mut v = export_json_schemas();
            if let Some(obj) = v.as_object_mut() {
                if let Some(v2) = export_json_schemas_v2().get("film_v2_schema").cloned() {
                    obj.insert("film_v2_schema".to_string(), v2);
                }
            }
            println!("{}", serde_json::to_string_pretty(&v)?);
        }
        Commands::Validate { project_dir } => {
            let report = validate_project_any(&project_dir);
            println!("{}", serde_json::to_string_pretty(&report)?);
            if !report.ok {
                std::process::exit(1);
            }
        }
        Commands::RenderFrame {
            project_dir,
            shot,
            frame,
            width,
            out,
            revision,
            profile,
            seed,
        } => {
            let opts = RenderOptions {
                revision,
                profile: profile.map(Into::into),
                seed,
            };
            let report = render_frame_png_with_options(
                &project_dir,
                &shot,
                frame,
                width,
                out.as_deref(),
                &opts,
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::RenderShot {
            project_dir,
            shot,
            width,
            max_frames,
            revision,
            profile,
            seed,
        } => {
            let opts = RenderOptions {
                revision,
                profile: profile.map(Into::into),
                seed,
            };
            let report =
                render_shot_preview_with_options(&project_dir, &shot, width, max_frames, &opts)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::ExportWeb { project_dir, out } => {
            let dir = if project_dir.is_file() {
                project_dir
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .to_path_buf()
            } else {
                project_dir
            };
            let report = export_web_cinema(&dir, out.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::RenderFinal {
            project_dir,
            width,
            job_file,
            revision,
            profile,
            seed,
        } => {
            let opts = RenderOptions {
                revision,
                profile: profile.map(Into::into),
                seed,
            };
            let report = render_project_final_with_options(
                &project_dir,
                width,
                job_file.as_deref(),
                &opts,
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Commands::Tools => {
            println!("{}", serde_json::to_string_pretty(&probe_tools())?);
        }
        Commands::Capabilities => {
            println!("{}", serde_json::to_string_pretty(&probe_capabilities())?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_v2_film_options_and_capabilities_subcommand() {
        let cap = Cli::try_parse_from(["cine3d", "capabilities"]).unwrap();
        assert!(matches!(cap.command, Commands::Capabilities));

        let rf = Cli::try_parse_from([
            "cine3d",
            "render-frame",
            "film.json",
            "--shot",
            "01",
            "--frame",
            "12",
            "--revision",
            "rev-1",
            "--profile",
            "pt",
            "--seed",
            "77",
        ])
        .unwrap();
        assert!(matches!(
            rf.command,
            Commands::RenderFrame {
                frame: 12,
                seed: Some(77),
                profile: Some(CliProfile::Pt),
                ..
            }
        ));

        let rs = Cli::try_parse_from([
            "cine3d",
            "render-shot",
            "film.json",
            "--shot",
            "02",
            "--revision",
            "rev-2",
            "--profile",
            "fast",
            "--seed",
            "9",
        ])
        .unwrap();
        assert!(matches!(
            rs.command,
            Commands::RenderShot {
                seed: Some(9),
                profile: Some(CliProfile::Fast),
                ..
            }
        ));

        let rfin = Cli::try_parse_from([
            "cine3d",
            "render-final",
            "film.json",
            "--revision",
            "rev-3",
            "--profile",
            "pt",
            "--seed",
            "5",
        ])
        .unwrap();
        assert!(matches!(
            rfin.command,
            Commands::RenderFinal {
                seed: Some(5),
                profile: Some(CliProfile::Pt),
                ..
            }
        ));
    }
}
