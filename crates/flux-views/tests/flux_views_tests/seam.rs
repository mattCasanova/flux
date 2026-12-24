use std::fs;
use std::path::Path;

fn sources_under(folder: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("a folder of sources") {
        let path = entry.expect("a source file").path();
        if path.is_dir() {
            sources_under(&path, found);
        } else {
            let text = fs::read_to_string(&path).expect("a source file's text");
            found.push((path.display().to_string(), text));
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    sources_under(&src, &mut found);
    assert!(found.len() > 10, "the views' sources have moved");
    found
}

// The views work in points. One pixel value leaves the renderer, the
// terminal's cell on its way to a shell's PTY, and it goes round the
// views: none names the type it travels in (`PixelSize`, and the
// `TerminalSize` that holds it) or who is asked for it
// (`CellPixels`).
#[test]
fn no_view_names_a_pixel_type_or_who_says_the_cell_in_pixels() {
    for (file, text) in sources() {
        for banned in ["PixelSize", "PixelRect", "TerminalSize", "CellPixels"] {
            assert!(!text.contains(banned), "{file} names {banned}");
        }
    }
}

// A view is handed the moment (`Context`'s `now`), so a test makes it
// up. The tests at a file's foot may read a clock.
#[test]
fn no_view_reads_a_clock() {
    for (file, text) in sources() {
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        for banned in ["Instant::now", "SystemTime"] {
            assert!(!shipped.contains(banned), "{file} names {banned}");
        }
    }
}
