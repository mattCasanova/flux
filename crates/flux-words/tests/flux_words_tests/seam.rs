#[test]
fn it_names_no_other_crate_of_fluxs() {
    let manifest = include_str!("../../Cargo.toml");
    let (_, listed) = manifest
        .split_once("[dependencies]")
        .expect("a list of dependencies");
    let (listed, _) = listed
        .split_once("[dev-dependencies]")
        .expect("the tests' after it");
    assert!(!listed.contains("flux-"), "{listed}");
}
