use flux_file::Format;
use toml::Table;

#[test]
fn a_format_with_no_migrations_is_at_version_1_and_each_adds_one() {
    fn nothing(_: &mut Table) {}
    let first = Format {
        migrations: &[],
        max_bytes: 0,
    };
    let third = Format {
        migrations: &[nothing, nothing],
        max_bytes: 0,
    };
    assert_eq!(first.current(), 1);
    assert_eq!(third.current(), 3);
}
