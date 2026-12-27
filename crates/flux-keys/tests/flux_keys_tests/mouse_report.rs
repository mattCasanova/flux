use flux_keys::{MouseDid, MouseReport, mouse_report_bytes};

const fn at(did: MouseDid, column: u16, row: u16) -> MouseReport {
    MouseReport { did, column, row }
}

// The old Flux's own cases: a cell is counted from one, column first.
#[test]
fn the_newer_form_names_what_it_did_and_its_cell_and_ends_in_a_small_m_at_a_release() {
    for (did, sent) in [
        (MouseDid::Pressed, "\x1b[<0;5;10M"),
        (MouseDid::Released, "\x1b[<0;5;10m"),
        (MouseDid::Dragged, "\x1b[<32;5;10M"),
        (MouseDid::Moved, "\x1b[<35;5;10M"),
        (MouseDid::WheelUp, "\x1b[<64;5;10M"),
        (MouseDid::WheelDown, "\x1b[<65;5;10M"),
    ] {
        let bytes = mouse_report_bytes(at(did, 4, 9), true);
        assert_eq!(bytes.as_deref(), Some(sent.as_bytes()), "{did:?}");
    }
    let far = mouse_report_bytes(at(MouseDid::Pressed, 999, 499), true);
    assert_eq!(far.as_deref(), Some(b"\x1b[<0;1000;500M".as_slice()));
}

#[test]
fn the_old_form_is_three_bytes_each_32_more_and_a_release_names_no_button() {
    for (did, code) in [
        (MouseDid::Pressed, 32),
        (MouseDid::Released, 35),
        (MouseDid::Dragged, 64),
        (MouseDid::Moved, 67),
        (MouseDid::WheelUp, 96),
        (MouseDid::WheelDown, 97),
    ] {
        let bytes = mouse_report_bytes(at(did, 4, 9), false);
        let sent = [0x1b, b'[', b'M', code, 37, 42];
        assert_eq!(bytes.as_deref(), Some(sent.as_slice()), "{did:?}");
    }
}

// A byte holds no more than 255, which is the 223rd cell.
#[test]
fn the_old_form_sends_nothing_for_a_cell_it_cannot_name() {
    let last = mouse_report_bytes(at(MouseDid::Pressed, 222, 222), false);
    assert_eq!(last.map(|bytes| bytes[4..].to_vec()), Some(vec![255, 255]));
    assert_eq!(
        mouse_report_bytes(at(MouseDid::Pressed, 223, 0), false),
        None
    );
    assert_eq!(
        mouse_report_bytes(at(MouseDid::Pressed, 0, 223), false),
        None
    );
}
