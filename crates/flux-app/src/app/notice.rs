//! The notice line: what it says now, and the flashes waiting their
//! turn on it.

use flux_renderer::NoticeTone;
use flux_types::NoticeStrip;

use super::App;

impl App {
    /// The one-line notice that belongs on screen now: a close
    /// confirmation while it is armed, else "zoomed" for as long as
    /// the tab hides panes (a pane that fills the tab must never be
    /// mistaken for the only one), else nothing.
    pub(crate) fn notice_text(&self, now: std::time::Instant) -> Option<String> {
        self.notice(now).map(|(text, _)| text)
    }

    /// [`Self::notice_text`] with how it should read: a question or a
    /// failure as a warning, a plain fact as information.
    pub(crate) fn notice(&self, now: std::time::Instant) -> Option<(String, NoticeTone)> {
        if let Some(theirs) = self.notices.current(now) {
            return Some(theirs);
        }
        let hidden = self
            .term
            .mux
            .focused_tab()
            .map_or(0, flux_mux::Tab::hidden_leaves);
        (hidden > 0).then(|| {
            let panes = if hidden == 1 { "pane" } else { "panes" };
            (
                format!("zoomed — {hidden} {panes} hidden"),
                NoticeTone::Info,
            )
        })
    }

    /// Say on screen what was wrong with the theme, if anything: the
    /// first fault and a count of the rest, all of which are in the
    /// log. Shown after any notice already up, not over it: at launch
    /// the session may have had something to say first.
    pub(crate) fn report_theme_problems(&mut self) {
        let Some(first) = self.prefs.theme_problems.first() else {
            return;
        };
        for problem in &self.prefs.theme_problems {
            log::warn!("{problem}");
        }
        let more = match self.prefs.theme_problems.len() - 1 {
            0 => String::new(),
            n => format!(" (+{n} more in the log)"),
        };
        // One line: cut the fault, never the count.
        let room = 96usize.saturating_sub(more.chars().count());
        let clean: Vec<char> = first
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let fault: String = if clean.len() > room {
            clean
                .iter()
                .take(room.saturating_sub(1))
                .chain(&['…'])
                .collect()
        } else {
            clean.into_iter().collect()
        };
        self.flash_in_turn(format!("{fault}{more}"), NoticeTone::Warning, true);
    }

    /// Say on screen that `[keys]` names an action there is no more
    /// (`tab_1`, whose key goes to `group_1` now), if it does: the
    /// first, and a count of the rest, all of which are in the log.
    /// The keymap was built without them.
    pub(crate) fn report_retired_keys(&mut self) {
        let retired = crate::keys::retired_in(&self.prefs.config.keys);
        let Some(first) = retired.first() else {
            return;
        };
        let more = match retired.len() - 1 {
            0 => String::new(),
            n => format!(" (+{n} more in the log)"),
        };
        self.flash_in_turn(format!("{first}{more}"), NoticeTone::Warning, false);
    }

    /// Show `text` as a notice once no other passing message is up:
    /// at once if none is, else when the one showing has had its
    /// time. For messages that must not be lost to a later one.
    pub(crate) fn flash_after(&mut self, text: String, tone: NoticeTone) {
        self.flash_in_turn(text, tone, false);
    }

    /// [`Self::flash_after`], saying whether the message is about a
    /// fault in the theme.
    fn flash_in_turn(&mut self, text: String, tone: NoticeTone, theme_fault: bool) {
        let now = self.now();
        if self.notices.say_in_turn(text, tone, theme_fault, now) {
            self.refresh_notice();
            self.view.request_redraw();
        }
    }

    /// Show `text` as a notice for a few seconds.
    pub(super) fn flash_notice(&mut self, text: String, tone: NoticeTone) {
        let now = self.now();
        self.notices.say(text, tone, now);
        self.refresh_notice();
        self.view.request_redraw();
    }

    /// Bring the notice on screen in line with [`Self::notice_text`]
    /// at `now`, if it is not already. Returns true if it changed.
    pub(crate) fn sync_notice(&mut self, now: std::time::Instant) -> bool {
        let wanted = self.notice_text(now);
        // Nothing to draw with yet: nothing can be out of step.
        let Some(renderer) = self.view.renderer.as_ref() else {
            return false;
        };
        if renderer.notice() == wanted.as_deref() {
            return false;
        }
        self.refresh_notice_at(now);
        true
    }

    /// Draw (or take down) the notice. Call after anything that
    /// changes what [`Self::notice_text`] returns, and after anything
    /// that moves or re-rasterizes it: a resize, a font change.
    pub(super) fn refresh_notice(&mut self) {
        self.refresh_notice_at(self.now());
    }

    fn refresh_notice_at(&mut self, now: std::time::Instant) {
        self.notice_drawn = self
            .notice(now)
            .map(|(text, tone)| NoticeStrip { text, tone });
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        match &self.notice_drawn {
            Some(strip) => renderer.set_notice(&strip.text, strip.tone),
            None => renderer.hide_notice(),
        }
    }
}

/// A path fit for one line of a notice: control characters dropped,
/// and a long one cut in the middle, keeping both ends.
pub(super) fn short_path(path: &std::path::Path) -> String {
    const KEEP: usize = 24;
    let clean: Vec<char> = path
        .display()
        .to_string()
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    if clean.len() <= KEEP * 2 + 1 {
        return clean.into_iter().collect();
    }
    let head: String = clean.iter().take(KEEP).collect();
    let tail: String = clean.iter().skip(clean.len() - KEEP).collect();
    format!("{head}…{tail}")
}
