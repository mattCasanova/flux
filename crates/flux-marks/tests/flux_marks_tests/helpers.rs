use flux_marks::{CommandLine, Fault, MarkError, MarkKind, Nonce, Replied, Reply, ShellMark, read};

// The bound as a script's writer is told it.
pub(crate) const MOST_BYTES: usize = 64 * 1024;

pub(crate) const NONCE: &str = "00112233445566778899aabbccddeeff";

pub(crate) fn nonce() -> Nonce {
    Nonce::new([
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ])
}

// A mark as a script ends it: a `;`, and how many bytes come before
// what follows it.
pub(crate) fn counted(so_far: impl AsRef<[u8]>) -> Vec<u8> {
    let mut payload = so_far.as_ref().to_vec();
    payload.push(b';');
    let count = payload.len().to_string();
    payload.extend_from_slice(count.as_bytes());
    payload
}

// What is before the signature and what is after it, each with the
// `;` inside it and none at its ends.
pub(crate) fn signed_by(nonce: &str, before: &str, after: impl AsRef<[u8]>) -> Vec<u8> {
    let mut so_far = format!("133;{before};flux={nonce}").into_bytes();
    if !after.as_ref().is_empty() {
        so_far.push(b';');
        so_far.extend_from_slice(after.as_ref());
    }
    counted(so_far)
}

pub(crate) fn signed(before: &str, after: impl AsRef<[u8]>) -> Vec<u8> {
    signed_by(NONCE, before, after)
}

// One of every shape there is, by its kind and its two sides.
pub(crate) const EVERY_SHAPE: [(MarkKind, &str, &str); 16] = [
    (MarkKind::PromptStart, "A", ""),
    (MarkKind::PromptEnd, "B", ""),
    (MarkKind::CommandStart, "C", ""),
    (MarkKind::CommandStart, "C", "line-too-long"),
    (MarkKind::CommandStart, "C", "line=git%20push%3B ls"),
    (MarkKind::CommandEnd, "D;1", ""),
    (MarkKind::CommandEnd, "D;127", "ms=1500"),
    (MarkKind::Folder, "F", "folder=/Users/me/a%20b"),
    (MarkKind::LineGoesOn, "S", ""),
    (MarkKind::Names, "N", "names=git ls 100%25"),
    (MarkKind::Reply, "R", "to=7;last=;line=git%20push%3B ls"),
    (MarkKind::Reply, "R", "to=12;last=3;line-too-long"),
    (MarkKind::Reply, "R", "to=1;last=1;taken"),
    (MarkKind::Reply, "R", "to=2;last=1;cut"),
    (MarkKind::Reply, "R", "to=;last=1;cut"),
    (MarkKind::Reply, "R", "to=3;last=;not-at-a-prompt"),
];

pub(crate) fn with_line(escaped: &[u8]) -> Vec<u8> {
    signed("C", [b"line=", escaped].concat())
}

pub(crate) fn with_line_back(escaped: &[u8]) -> Vec<u8> {
    signed("R", [b"to=1;last=;line=", escaped].concat())
}

pub(crate) fn with_folder(escaped: &[u8]) -> Vec<u8> {
    signed("F", [b"folder=", escaped].concat())
}

pub(crate) fn read_it(payload: &[u8]) -> Result<Option<ShellMark>, MarkError> {
    read(payload, &nonce())
}

pub(crate) const fn broken(kind: MarkKind, why: Fault) -> Result<Option<ShellMark>, MarkError> {
    Err(MarkError::Broken {
        kind: Some(kind),
        why,
    })
}

pub(crate) fn line_read(payload: &[u8]) -> Vec<u8> {
    match read_it(payload) {
        Ok(Some(ShellMark::CommandStart(CommandLine::Said(line)))) => line.into_bytes(),
        other => panic!("no line was read: {other:?}"),
    }
}

pub(crate) fn line_back_read(payload: &[u8]) -> Vec<u8> {
    match read_it(payload) {
        Ok(Some(ShellMark::Reply(Reply {
            to: Some(1),
            last: None,
            said: Replied::Line(line),
        }))) => line.into_bytes(),
        other => panic!("no line handed back was read: {other:?}"),
    }
}

pub(crate) fn folder_read(payload: &[u8]) -> Vec<u8> {
    match read_it(payload) {
        Ok(Some(ShellMark::Folder(folder))) => folder.into_bytes(),
        other => panic!("no folder was read: {other:?}"),
    }
}

// Which bytes a shell escapes besides those it must.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Escapes {
    // As a zsh or a bash script can.
    WhatItMust,
    // As fish's `string escape --style=url` does.
    AllButAUrls,
}

pub(crate) fn escaped(bytes: &[u8], escapes: Escapes) -> Vec<u8> {
    let mut sent = Vec::new();
    for &byte in bytes {
        let plain = match escapes {
            Escapes::WhatItMust => matches!(byte, b' '..=b'~') && byte != b'%' && byte != b';',
            Escapes::AllButAUrls => byte.is_ascii_alphanumeric() || b"/._~-".contains(&byte),
        };
        if plain {
            sent.push(byte);
        } else {
            sent.extend_from_slice(format!("%{byte:02X}").as_bytes());
        }
    }
    sent
}

// Dice with a seed, so a test that fails fails again.
#[derive(Debug)]
pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).expect("31 bits") % sides
    }
}
