#[test]
fn of_fluxs_crates_it_names_the_history_the_files_and_what_completes_a_word() {
    let manifest = include_str!("../../Cargo.toml");
    let (_, listed) = manifest
        .split_once("[dependencies]")
        .expect("a list of dependencies");
    let (listed, _) = listed
        .split_once("[dev-dependencies]")
        .expect("the tests' after it");
    let of_flux: Vec<&str> = listed
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("flux-"))
        .collect();
    assert_eq!(of_flux, ["flux-complete", "flux-file", "flux-history"]);
}
