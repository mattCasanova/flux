use flux_keys::{KeyboardReport, keyboard_report_bytes};

#[test]
fn the_keyboard_gained_and_lost_are_csi_i_and_csi_o() {
    assert_eq!(keyboard_report_bytes(KeyboardReport::Gained), b"\x1b[I");
    assert_eq!(keyboard_report_bytes(KeyboardReport::Lost), b"\x1b[O");
}
