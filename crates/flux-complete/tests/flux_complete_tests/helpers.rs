use std::path::PathBuf;

use flux_complete::{Around, Asked, Candidate, Edit, Found, Kind, Unoffered, asked};

pub(crate) const LINK_TO_A_FOLDER: Kind = Kind::Link {
    is_to_a_folder: true,
};
pub(crate) const LINK: Kind = Kind::Link {
    is_to_a_folder: false,
};
pub(crate) const BRANCH: Kind = Kind::Branch { is_current: false };

// A name with a slash after it is a folder's.
pub(crate) fn found(names: &[&str]) -> Vec<Candidate> {
    let of = |name: &&str| match name.strip_suffix('/') {
        Some(name) => one(name, Kind::Folder),
        None => one(name, Kind::File),
    };
    names.iter().map(of).collect()
}

pub(crate) fn one(name: &str, kind: Kind) -> Candidate {
    Candidate::of(name.as_bytes(), kind).unwrap_or_else(|| panic!("{name:?} can be typed"))
}

// The line, and the caret where the bar is, or else at its end.
pub(crate) fn line(marked: &str) -> (String, usize) {
    match marked.split_once('|') {
        Some((before, after)) => (format!("{before}{after}"), before.len()),
        None => (marked.to_owned(), marked.len()),
    }
}

pub(crate) fn around() -> Around {
    Around {
        home: Some(PathBuf::from("/home/me")),
        panes: Some(PathBuf::from("/pane")),
    }
}

pub(crate) fn at(marked: &str) -> Asked {
    ask(marked).unwrap_or_else(|why| panic!("{marked:?}: {why}"))
}

pub(crate) fn ask(marked: &str) -> Result<Asked, Unoffered> {
    let (line, caret) = line(marked);
    asked(&line, caret, &around())
}

// All that was found for a question.
pub(crate) fn answer(to: &Asked, candidates: &[Candidate]) -> Found {
    Found {
        look: to.look().clone(),
        candidates: candidates.to_vec(),
        is_cut: false,
    }
}

// With a bar where the caret comes to be.
pub(crate) fn after(marked: &str, edit: &Edit) -> String {
    let (mut line, _) = line(marked);
    let caret = edit.over.start + edit.text.len();
    line.replace_range(edit.over.clone(), &edit.text);
    line.insert(caret, '|');
    line
}

pub(crate) fn offered(marked: &str, candidates: &[Candidate]) -> Vec<String> {
    let asked = at(marked);
    let found = answer(&asked, candidates);
    let fits = asked.fits(&found).expect("it was found for this");
    let rows = fits.those.into_iter().map(|fits| asked.row(fits).name);
    rows.collect()
}

// The line once Tab has done what needs no choice.
pub(crate) fn tabbed(marked: &str, candidates: &[Candidate]) -> Option<String> {
    let asked = at(marked);
    let edit = asked.slash().or_else(|| {
        let found = answer(&asked, candidates);
        asked.fits(&found).and_then(|fits| asked.at_once(&fits))
    });
    edit.map(|edit| after(marked, &edit))
}

pub(crate) fn numbers(mut seed: u64) -> impl FnMut(usize) -> usize {
    move |below| {
        seed ^= seed << 13_u32;
        seed ^= seed >> 7_u32;
        seed ^= seed << 17_u32;
        usize::try_from(seed % 1_000_003).expect("a small number") % below
    }
}
