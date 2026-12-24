// The terminal keeps lines with this and the views will draw from
// it: it names what a cell is and the pure types every layer
// shares, and nothing that runs, draws or reads a screen.
#[test]
fn it_names_only_the_cells_and_the_math_of_fluxs_crates() {
    let manifest = include_str!("../../Cargo.toml");
    let named: Vec<&str> = manifest
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("flux-"))
        .collect();
    assert_eq!(named, ["flux-cells", "flux-math", "flux-testlog"]);
    for banned in ["alacritty", "winit", "wgpu"] {
        assert!(!manifest.contains(banned), "{banned}");
    }
}
