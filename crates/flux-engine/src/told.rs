use std::ffi::OsStr;
use std::mem;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::time::Instant;

use flux_mux::PaneId;
use flux_paneframe::{
    BlockId, Changed, ChangesTold, CommandLine, Facts, HiddenBytes, ProgramNotice, ProgramSays,
    Progress, Stands,
};
use flux_views::{Bar, Dot, FootSays, RowSays};

use crate::branches::BranchAsked;
use crate::quiet::Quiet;
use crate::run_time::RunTime;
use crate::shell::Signs;
use crate::watched::Watched;

// What a shell's marks told of it at the last take, and what comes of that:
// what its tab's row says, how long its command has run, and which branch is
// to be looked up.
#[derive(Debug)]
pub(crate) struct Told {
    pane: PaneId,
    facts: Facts,
    // What ended while the pane's tab was not in front.
    watched: Watched,
    // Whether its tab's row says another thing of it than at the last
    // look.
    row_changed: bool,
    // A notice a program put up while its tab was not in front, until it
    // is said on screen: the last of them.
    notice: Option<ProgramNotice>,
    // The prompt a branch was last asked for, and the folder it was in.
    branch_asked: Option<(BlockId, HiddenBytes)>,
    // How much is changed in a folder's repository, as git last said, and
    // the folder it was asked of.
    changes: Option<(HiddenBytes, Changed)>,
    pub(crate) run_time: RunTime,
    pub(crate) quiet: Quiet,
}

impl Told {
    pub(crate) fn nothing(pane: PaneId) -> Self {
        Self {
            pane,
            facts: Facts::NONE,
            watched: Watched::default(),
            row_changed: false,
            notice: None,
            branch_asked: None,
            changes: None,
            run_time: RunTime::default(),
            quiet: Quiet::default(),
        }
    }

    pub(crate) fn show(&mut self, shown: bool) {
        let said = self.says();
        if shown && self.watched != Watched::InFront {
            self.branch_may_be_another();
        }
        self.watched.show(shown);
        self.row_changed |= self.says() != said;
    }

    // Its tab or the window comes to the front: another program may have
    // changed the branch since the prompt was drawn, so a prompt that waits
    // is asked for again. One whose command runs keeps the branch that began
    // on.
    pub(crate) fn branch_may_be_another(&mut self) {
        if self.facts.running.is_none() {
            self.branch_asked = None;
        }
    }

    pub(crate) fn learn(&mut self, facts: Facts) {
        let said = self.says();
        let running = facts.running.as_ref().map(|runs| runs.block);
        self.run_time.seen(running);
        self.quiet.seen(running);
        let was = mem::replace(&mut self.facts, facts);
        self.watched.learn(&was, &self.facts);
        // One put up in the tab in front is in a pane the person looks at,
        // and is said nowhere else: iTerm's rule.
        if self.facts.noticed != was.noticed && self.watched != Watched::InFront {
            self.notice.clone_from(&self.facts.notice);
        }
        self.row_changed |= self.says() != said;
        // `flux-marks` reads no such folder. None is not one: the shell
        // has said none, or its mark was broken, which the log has.
        if self.facts.folder != was.folder && self.facts.folder.is_some() && self.folder().is_none()
        {
            log::error!(
                "the shell of {:?} says it is in a folder that is not named from the root: \
                 the pane keeps the one it had",
                self.pane
            );
        }
    }

    // What the command that runs shows for itself. One that says what it
    // is doing is taken at its word, and at rest it shows nothing: the old
    // Flux's. The guess is for those that say nothing.
    fn runs_dot(&self) -> Option<Dot> {
        self.facts.running.as_ref()?;
        match self.facts.says {
            Some(ProgramSays::Blocked) => Some(Dot::NeedsYou),
            Some(ProgramSays::Idle | ProgramSays::Done | ProgramSays::Error) => None,
            None if self.quiet.waits() => Some(Dot::Waiting),
            Some(ProgramSays::Working) | None => Some(Dot::Running),
        }
    }

    // The bar of the command that runs: filled as far as it says it has
    // got, where it says. One that says no such thing has the bar that
    // slides for as long as it is at work, the old Flux's (and Matt's,
    // 2026-12-31): not while it waits for the person, nor once it says it
    // is at rest.
    pub(crate) fn bar(&self) -> Option<Bar> {
        let at_work = (self.runs_dot() == Some(Dot::Running)).then_some(Progress {
            stands: Stands::Going,
            done: None,
        });
        Some(Bar {
            progress: self.facts.progress.or(at_work)?,
            since: self.run_time.since(),
        })
    }

    // A look at the command that runs, by the clock. True when its row says
    // another thing for it.
    pub(crate) fn look(&mut self, now: Instant, signs: Signs) -> bool {
        let changed = self.quiet.look(now, signs);
        self.row_changed |= changed;
        changed
    }

    // What its tab's row says of it. The branch is the newest prompt's,
    // and is not said once the shell has gone on to another folder: the row
    // names that one, and what branch it is on is not known until a prompt
    // is drawn there.
    pub(crate) fn says(&self) -> RowSays {
        let runs = self.facts.running.as_ref();
        let prompt = self.facts.prompt.as_ref();
        RowSays {
            title: runs.and_then(|runs| runs.title.clone()),
            command: runs.and_then(|runs| match &runs.line {
                CommandLine::Said(line) => Some(line.clone()),
                CommandLine::TooLong | CommandLine::NotKnown => None,
            }),
            branch: prompt
                .filter(|prompt| prompt.folder == self.facts.folder)
                .and_then(|prompt| prompt.branch.clone()),
            doing: self.facts.doing.clone(),
            dot: self.runs_dot().max(self.watched.unseen()),
            bar: self.bar(),
        }
    }

    // Where the shell is now, and the branch its row says. What is changed
    // is not said once the shell has gone on to another folder than git was
    // asked of: it is asked of that one at the prompt drawn there. Until git
    // answers a prompt drawn in the same folder, the last count stands.
    pub(crate) fn foot(&self) -> FootSays {
        let folder = self.facts.folder.as_ref();
        let changes = self.changes.as_ref();
        FootSays {
            folder: folder.cloned().filter(is_from_the_root),
            branch: self.says().branch,
            changes: changes
                .filter(|(of, _)| Some(of) == folder)
                .map(|(_, changes)| *changes),
        }
    }

    // True when the strip says another count for it.
    pub(crate) fn changes_are(&mut self, told: &ChangesTold) -> bool {
        let said = self.foot().changes;
        self.changes = told.changes.map(|changes| (told.folder.clone(), changes));
        self.foot().changes != said
    }

    // Given once.
    pub(crate) const fn notice_to_say(&mut self) -> Option<ProgramNotice> {
        self.notice.take()
    }

    // True once for each time that changed, or for several at once.
    pub(crate) const fn row_changed(&mut self) -> bool {
        mem::replace(&mut self.row_changed, false)
    }

    // Where the shell last said it is. The disk is asked nothing, and the
    // folder may have gone since: a shell started in it then starts in
    // the home folder (`shell_sessions.rs`).
    pub(crate) fn folder(&self) -> Option<&Path> {
        self.facts.folder.as_ref().and_then(from_the_root)
    }

    // The newest prompt's branch is to be looked up, once a prompt and a
    // folder, as one drawn again may be in another: as it is drawn, which
    // is as near as Flux comes to the branch its command will run on. It is
    // asked for in the prompt's own folder, as the shell may have gone on
    // to another.
    pub(crate) fn branch_to_ask(&mut self) -> Option<BranchAsked> {
        let prompt = self.facts.prompt.as_ref()?;
        let folder = prompt.folder.as_ref()?;
        let this = Some((prompt.block, folder.clone()));
        if self.branch_asked == this || from_the_root(folder).is_none() {
            return None;
        }
        self.branch_asked = this;
        Some(BranchAsked {
            pane: self.pane,
            prompt: prompt.block,
            folder: folder.clone(),
        })
    }
}

fn is_from_the_root(folder: &HiddenBytes) -> bool {
    from_the_root(folder).is_some()
}

fn from_the_root(folder: &HiddenBytes) -> Option<&Path> {
    let folder = Path::new(OsStr::from_bytes(folder.as_bytes()));
    folder.is_absolute().then_some(folder)
}
