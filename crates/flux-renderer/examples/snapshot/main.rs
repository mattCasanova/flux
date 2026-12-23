// Draws a fixed scene with no window and writes it as a PNG, so a
// change to drawing can be looked at, by a person or an agent, without
// running the app or recording the screen:
//
//     cargo run -p flux-renderer --example snapshot -- /tmp/flux.png
//     cargo run -p flux-renderer --example snapshot -- target/pictures/card-2x.png card 2
//
// The scene is `shapes` when none is named, and the scale 1.

mod card;
mod shapes;

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::{CellSize, Measure as _, TerminalFace};
use flux_math::num::whole_pixels;
use flux_math::{PixelSize, Scale, Size};
use flux_renderer::Renderer;

// The default settings' font; where Menlo is not installed another
// monospace family stands in.
const TERMINAL: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};
const TERMINAL_SIZE: f32 = 14.0;
const DEFAULT_SCENE: &str = "shapes";
const DEFAULT_SCALE: Scale = Scale(1.0);
const SCENES: [(&str, LayOut); 2] = [(DEFAULT_SCENE, shapes::scene), ("card", card::scene)];
// The cell is measured before the scene is laid out and the picture
// sized, so the renderer starts with a frame of no account.
const BEFORE_THE_SCENE: PixelSize = PixelSize {
    width: 1,
    height: 1,
};

struct Scene {
    size: Size,
    background: Color,
    list: DrawList,
}

// A scene is laid out from the terminal's cell, as a view is.
type LayOut = fn(CellSize) -> Scene;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next().map(PathBuf::from) else {
        say("usage: cargo run -p flux-renderer --example snapshot -- <file.png> [scene] [scale]");
        return ExitCode::FAILURE;
    };
    let scene = args.next().map_or_else(
        || DEFAULT_SCENE.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let scale = args
        .next()
        .map(|scale| scale.to_string_lossy().into_owned());
    match snapshot(&path, &scene, scale.as_deref()) {
        Ok(()) => {
            say(&format!("wrote {}", path.display()));
            ExitCode::SUCCESS
        }
        Err(error) => {
            let mut links = vec![error.to_string()];
            let mut cause = error.source();
            while let Some(link) = cause {
                links.push(link.to_string());
                cause = link.source();
            }
            say(&format!("no snapshot: {}", links.join(": ")));
            ExitCode::FAILURE
        }
    }
}

fn snapshot(path: &Path, name: &str, scale: Option<&str>) -> Result<(), Box<dyn Error>> {
    let lay_out = scene_called(name)?;
    let scale = scale.map_or(Ok(DEFAULT_SCALE), scale_named)?;
    let mut renderer = Renderer::headless(BEFORE_THE_SCENE, scale, TERMINAL)?;
    let cell = renderer.cell(TERMINAL_SIZE);
    say(&format!(
        "a cell is {} by {} points",
        cell.width, cell.height
    ));
    let scene = lay_out(cell);
    renderer.resize(PixelSize {
        width: whole_pixels(scale.pixels(scene.size.width)),
        height: whole_pixels(scale.pixels(scene.size.height)),
    });
    let frame = renderer.capture(scene.background, &scene.list)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    frame.write_png(path)?;
    Ok(())
}

fn scene_called(name: &str) -> Result<LayOut, Box<dyn Error>> {
    SCENES
        .into_iter()
        .find(|&(known, _)| known == name)
        .map(|(_, lay_out)| lay_out)
        .ok_or_else(|| {
            let known: Vec<&str> = SCENES.iter().map(|&(known, _)| known).collect();
            format!(
                "no scene called \"{name}\" (there are: {})",
                known.join(", ")
            )
            .into()
        })
}

fn scale_named(text: &str) -> Result<Scale, Box<dyn Error>> {
    match text.parse::<f32>() {
        Ok(scale) if scale.is_finite() && scale > 0.0 => Ok(Scale(scale)),
        Ok(_) | Err(_) => {
            Err(format!("\"{text}\" is no scale: a number above 0, as 1, 1.5 or 2").into())
        }
    }
}

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
