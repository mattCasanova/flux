//! Tab groups: bringing one forward, starting one, and moving the tab
//! on screen up or down the list, into another at a group's edge. The
//! groups themselves are the mux's; this is what each change asks of
//! the window.

use super::App;

/// Where a digit key goes: a tab, by its place among the tabs, or a
/// group, by its place among the groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Digit {
    Tab(usize),
    Group(usize),
}

/// Where digit key `n` (from 0) goes, with `groups` groups and `tabs`
/// tabs. With one group the digits go to the tabs, as they did before
/// there were groups: the `n`th row of the list, the settings page
/// among them. With more they go to the groups. Nowhere past the last.
/// The keys and the sidebar's hints both ask here.
pub(super) const fn digit_goes_to(groups: usize, tabs: usize, n: usize) -> Option<Digit> {
    if groups < 2 {
        if n < tabs { Some(Digit::Tab(n)) } else { None }
    } else if n < groups {
        Some(Digit::Group(n))
    } else {
        None
    }
}

impl App {
    /// Digit key `n` (from 0): show the tab or bring forward the group
    /// it goes to now ([`digit_goes_to`]). Past the last it does
    /// nothing, as a digit past the last tab always did.
    pub(super) fn go_to_digit(&mut self, n: usize) {
        let groups = self.term.mux.groups().len();
        match digit_goes_to(groups, self.term.mux.tabs.len(), n) {
            Some(Digit::Tab(index)) => self.select_tab(index),
            Some(Digit::Group(k)) => self.select_group(k),
            None => {}
        }
    }

    /// Bring group `k` (from 0) forward: the tab last in front there
    /// comes back. A group already in front stays as it is.
    pub(super) fn select_group(&mut self, k: usize) {
        self.leaving_settings();
        if self.term.mux.select_group(k) {
            self.after_tab_switch();
        }
    }

    /// Bring the next (`step` 1) or previous (-1) group forward. False,
    /// with nothing done, when there is one group: the key is not
    /// ours, so the settings page is not left, and keeps a number
    /// being typed (leaving would drop it).
    pub(super) fn cycle_group(&mut self, step: i32) -> bool {
        let groups = self.term.mux.groups().len();
        if groups < 2 {
            return false;
        }
        self.leaving_settings();
        let moved = self.term.mux.cycle_group(step);
        if moved {
            self.after_tab_switch();
        } else {
            log::error!("a step of {step} among {groups} groups brought none forward");
        }
        moved
    }

    /// Start a new group after the one in front, with a new tab in the
    /// focused pane's folder, and show it.
    pub(super) fn new_group(&mut self) {
        self.open_beside_focus("group", |mux, new| mux.create_group(new).map(|_| ()));
    }

    /// Move the tab on screen one place up (`step` -1) or down (1) the
    /// list: past its neighbour in its group, or, at its group's edge,
    /// into the group beside it, whose box it then shows in. It stays
    /// on screen: its panes, its find bar and its layout are left as
    /// they are. The sidebar is drawn again, the row under the pointer
    /// looked for again (the rows moved under it; none while a drag
    /// runs), and the session is saved. At either end of the list
    /// nothing is done, and the key is still taken: it is one a person
    /// holds to send a tab to the top, and at a prompt its arrow would
    /// walk the history. False only with no shell on screen (a page in
    /// front, whose own Up and Down then get the key).
    pub(super) fn move_tab(&mut self, step: i32) -> bool {
        let mux = &mut self.term.mux;
        if mux.focused_tab().is_none_or(|tab| tab.page().is_some()) {
            return false;
        }
        if mux.step_tab(step) {
            self.update_sidebar();
            self.hover_under_pointer();
            self.view.request_redraw();
            let now = self.now();
            self.term.session_changed(now);
        }
        true
    }
}
