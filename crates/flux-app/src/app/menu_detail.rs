//! What the card beside the completion menu says about the entry
//! stood on: its path, what it is, how big, when it last changed and
//! who may do what with it. One look at the disk for the one entry,
//! made when the menu moves to it. A branch's card is what git last
//! listed of it: whether it is checked out, and its last commit.

use std::path::Path;
use std::time::SystemTime;

use flux_git::Branch;
use flux_input::CandidateKind;
use flux_renderer::MenuDetail;
use flux_types::num;

use super::App;

impl App {
    /// The card for the entry stood on in the completion menu: a
    /// branch's from what git last listed, a path's from the disk.
    pub(super) fn detail_of_picked(&mut self) -> Option<MenuDetail> {
        let picked = self.typing.autocomplete.selected()?;
        if !matches!(picked.kind, CandidateKind::Branch { .. }) {
            return self.typing.detail_of_picked();
        }
        let Some(branch) = self
            .branches_in_front()
            .and_then(|branches| branches.iter().find(|branch| branch.name == picked.name))
        else {
            // git listed the branches again since the menu opened.
            log::debug!("{} is no longer among the branches: no card", picked.name);
            return None;
        };
        Some(super::typing::branch_card(branch))
    }
}

/// The card for `branch`, at `now`: its name, whether it is checked
/// out, and its last commit's subject and age.
pub(super) fn branch_detail(branch: &Branch, now: SystemTime) -> MenuDetail {
    let kind = if branch.current {
        "Branch · checked out"
    } else {
        "Branch"
    };
    let now = match now.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(since) => since.as_secs(),
        Err(e) => {
            log::error!("the clock reads before 1970 ({e}): a commit's age is not known");
            0
        }
    };
    MenuDetail {
        path: branch.name.clone(),
        facts: vec![
            kind.to_owned(),
            branch.subject.clone(),
            format!(
                "Committed {}",
                flux_input::history::ago(num::u64_from_usize(branch.committed), now)
            ),
        ],
        mode: None,
    }
}

/// The most entries of a folder that are counted; a folder with more
/// is "1000+".
const COUNT_MOST: usize = 1000;

/// The card for the entry at `path`, shown as `shown` (the path as it
/// will be typed). `count_items` is false to leave a folder's
/// entries uncounted.
pub(super) fn detail(path: &Path, shown: &str, now: SystemTime, count_items: bool) -> MenuDetail {
    let mut mode = None;
    let facts = match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            let kind = if meta.is_symlink() {
                match std::fs::read_link(path) {
                    Ok(target) => format!("Link to {}", target.display()),
                    Err(e) => {
                        log::debug!("reading the link {}: {e}", path.display());
                        "Link".to_string()
                    }
                }
            } else if meta.is_dir() {
                match count_items.then(|| items_in(path)).flatten() {
                    Some(count) => format!("Directory · {count}"),
                    None => "Directory".to_string(),
                }
            } else if meta.is_file() {
                format!("File · {}", size(meta.len()))
            } else {
                "Special".to_string()
            };
            let mut facts = vec![kind];
            if let Ok(changed) = meta.modified() {
                facts.push(format!("Changed {}", ago(changed, now)));
            }
            mode = permissions(&meta);
            facts
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec!["No longer there".to_string()],
        Err(e) => {
            log::debug!("completion detail for {}: {e}", path.display());
            vec!["Cannot be read".to_string()]
        }
    };
    MenuDetail {
        path: shown.to_string(),
        facts,
        mode,
    }
}

/// How many entries the folder at `path` holds, in words. `None` if
/// it cannot be listed.
fn items_in(path: &Path) -> Option<String> {
    let entries = match std::fs::read_dir(path) {
        Ok(entries) => entries,
        Err(e) => {
            // Often a folder this user may not open: its row says
            // "Directory" and its permissions say why.
            log::debug!("counting what is in {}: {e}", path.display());
            return None;
        }
    };
    let count = entries.take(COUNT_MOST + 1).count();
    Some(match count {
        0 => "empty".to_string(),
        1 => "1 item".to_string(),
        n if n > COUNT_MOST => format!("{COUNT_MOST}+ items"),
        n => format!("{n} items"),
    })
}

/// A size as a person says it: "512 bytes", "4.2 KB", "13 MB".
fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes == 1 {
        return "1 byte".to_string();
    }
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut value = num::f64_from_u64(bytes) / 1000.0;
    let [mut unit, larger @ ..] = UNITS;
    for next in larger {
        if value < 999.5 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    if value < 9.95 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

/// How long before `now` the time `then` was, in words. Counted in
/// whole seconds from 1970, as the history counts its times.
fn ago(then: SystemTime, now: SystemTime) -> String {
    // A time is so many seconds after 1970 or so many before it
    // (a file may be dated 1960): one of the two is 0.
    let from_1970 = |time: SystemTime| match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => (after.as_secs(), 0),
        Err(before) => (0, before.duration().as_secs()),
    };
    let (then_after, then_before) = from_1970(then);
    let (now_after, now_before) = from_1970(now);
    // `now - then`, with each side's seconds before 1970 moved over
    // to the other so that nothing is negative.
    flux_input::history::ago(
        then_after.saturating_add(now_before),
        now_after.saturating_add(then_before),
    )
}

/// Who may read, write and run it, as `ls -l` writes it
/// (`rwxr-xr-x`): the owner, the group, everyone else.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "its twin for other systems has nothing to say of a file that can be written, so both return an `Option`"
)]
fn permissions(meta: &std::fs::Metadata) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    Some(mode_words(meta.permissions().mode()))
}

#[cfg(not(unix))]
fn permissions(meta: &std::fs::Metadata) -> Option<String> {
    meta.permissions()
        .readonly()
        .then(|| "Read only".to_string())
}

#[cfg_attr(
    not(unix),
    expect(
        dead_code,
        reason = "only the unix `permissions` writes a mode in words"
    )
)]
fn mode_words(mode: u32) -> String {
    "rwxrwxrwx"
        .chars()
        .enumerate()
        .map(|(bit, letter)| {
            if mode & (0o400 >> bit) == 0 {
                '-'
            } else {
                letter
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_said_as_a_person_would() {
        assert_eq!(size(0), "0 bytes");
        assert_eq!(size(1), "1 byte");
        assert_eq!(size(999), "999 bytes");
        assert_eq!(size(1_000), "1.0 KB");
        assert_eq!(size(4_210), "4.2 KB");
        assert_eq!(size(9_960), "10 KB");
        assert_eq!(size(999_400), "999 KB");
        assert_eq!(size(999_600), "1.0 MB");
        assert_eq!(size(13_400_000), "13 MB");
        assert_eq!(size(2_500_000_000), "2.5 GB");
        assert_eq!(size(u64::MAX), "18446744 TB");
    }

    #[test]
    fn a_time_before_1970_is_as_long_ago_as_it_was() {
        use std::time::Duration;
        const YEAR: Duration = Duration::from_secs(31_536_000);
        let epoch = SystemTime::UNIX_EPOCH;
        // Dated ten years before 1970 and looked at one year after.
        assert_eq!(ago(epoch - YEAR * 10, epoch + YEAR), "11 years ago");
        // A clock that is itself before 1970.
        assert_eq!(ago(epoch - YEAR * 3, epoch - YEAR), "2 years ago");
        assert_eq!(ago(epoch + YEAR, epoch - YEAR), "just now");
        // After 1970 it is whole seconds taken from whole seconds.
        let at = |millis: u64| epoch + Duration::from_millis(millis);
        assert_eq!(ago(at(100_900), at(160_100)), "1 minute ago");
        assert_eq!(ago(at(100_100), at(159_900)), "just now");
        assert_eq!(ago(at(160_000), at(100_000)), "just now");
    }

    #[test]
    fn permissions_are_written_as_ls_writes_them() {
        assert_eq!(mode_words(0o644), "rw-r--r--");
        assert_eq!(mode_words(0o755), "rwxr-xr-x");
        assert_eq!(mode_words(0o100_600), "rw-------", "file type bits ignored");
        assert_eq!(mode_words(0o000), "---------");
        assert_eq!(mode_words(0o777), "rwxrwxrwx");
    }

    #[cfg(unix)]
    #[test]
    fn the_card_says_what_an_entry_is() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("flux-menu-detail-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(dir.join("src/inner")).unwrap();
        std::fs::write(dir.join("src/a.rs"), "x").unwrap();
        std::fs::write(dir.join("notes.md"), vec![b'x'; 4_210]).unwrap();
        std::fs::set_permissions(dir.join("notes.md"), std::fs::Permissions::from_mode(0o640))
            .unwrap();
        std::fs::set_permissions(dir.join("src"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink("notes.md", dir.join("latest")).unwrap();
        let now = SystemTime::now();

        let file = detail(&dir.join("notes.md"), "notes.md", now, true);
        assert_eq!(file.path, "notes.md");
        assert_eq!(file.facts, ["File · 4.2 KB", "Changed just now"]);
        assert_eq!(file.mode.as_deref(), Some("rw-r-----"));

        let folder = detail(&dir.join("src"), "src/", now, true);
        assert_eq!(folder.facts, ["Directory · 2 items", "Changed just now"]);
        assert_eq!(folder.mode.as_deref(), Some("rwxr-xr-x"));
        // A folder on a slow disk is not listed to count it.
        let uncounted = detail(&dir.join("src"), "src/", now, false);
        assert_eq!(uncounted.facts[0], "Directory");
        assert_eq!(
            detail(&dir.join("src/inner"), "src/inner/", now, true).facts[0],
            "Directory · empty"
        );

        let link = detail(&dir.join("latest"), "latest", now, true);
        assert_eq!(link.facts[0], "Link to notes.md");

        let gone = detail(&dir.join("nope"), "nope", now, true);
        assert_eq!(gone.facts, ["No longer there"]);
        assert_eq!(gone.mode, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
