//! A name typed for the tab on screen or the group in front
//! (`RenameTab`, `RenameGroup`), in a one-line field in its row of the
//! sidebar. While the field is open it has every key: no other action
//! runs, by key, menu bar or palette, until Enter keeps the name or
//! Esc drops it. Quit alone goes through, and drops it.

mod keys;

use flux_input::InputEditor;

use super::App;
use crate::keys::Action;
use crate::mux::MuxState;

/// A name being typed in a row of the sidebar.
pub(in crate::app) struct Naming {
    target: Target,
    /// The line being typed. Only its line editing is used: nothing
    /// here takes the line or touches its history.
    editor: InputEditor,
    /// The sidebar was hidden and is shown for this: hidden again at
    /// the end.
    showed_sidebar: bool,
}

impl Naming {
    /// What has been typed.
    pub(in crate::app) fn text(&self) -> &str {
        self.editor.buffer()
    }

    /// How many characters come before the text cursor.
    pub(in crate::app) fn caret(&self) -> usize {
        self.editor.cursor_col()
    }

    /// A group is being named: with one group and no name, its row is
    /// shown for the naming.
    pub(in crate::app) const fn names_a_group(&self) -> bool {
        matches!(self.target, Target::Group(_))
    }
}

/// What is being named. Held by a tab's id, never by a place, so
/// that the right tab or group is named however the tabs move while
/// the name is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// The tab with this id.
    Tab(u64),
    /// The group that holds the tab with this id: its front tab when
    /// the field opened.
    Group(u64),
}

/// Where what is being named is, as the tabs stand now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Named {
    /// The tab at this place among the tabs.
    Tab(usize),
    /// The group at this place among the groups.
    Group(usize),
}

/// How a naming ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Ended {
    /// Enter, or a press elsewhere: the name is stored.
    Kept,
    /// Esc, Quit, or what was named went away: nothing is stored.
    Dropped,
}

impl App {
    /// `RenameTab`: name the tab on screen. (With the settings page in
    /// front it never comes here: the page has no name to give.)
    pub(super) fn rename_tab(&mut self) {
        self.name_tab_at(self.term.mux.current_tab);
    }

    /// `RenameGroup`: name the open group, which with the settings
    /// page in front is the group of the shell behind it. With no
    /// shell left there is no group, and nothing happens.
    pub(super) fn rename_group(&mut self) {
        let Some(k) = self.term.mux.open_group() else {
            log::info!("no shell is left, so no group is open: there is none to name");
            return;
        };
        self.name_group_at(k);
    }

    /// Open the field on the tab at `index`, holding its name if it
    /// has one. A page keeps its own name: nothing happens.
    pub(in crate::app) fn name_tab_at(&mut self, index: usize) {
        let Some(tab) = self.term.mux.tabs.get(index) else {
            log::error!(
                "tab {index} was to be named, and there are {} tabs",
                self.term.mux.tabs.len()
            );
            return;
        };
        if tab.page().is_none() {
            let name = tab.name().map(str::to_owned);
            self.open_name_field(Target::Tab(tab.id), name.as_deref());
        }
    }

    /// Open the field on group `k`, held by its front tab, holding the
    /// group's name if it has one.
    pub(in crate::app) fn name_group_at(&mut self, k: usize) {
        let groups = self.term.mux.groups();
        let Some(group) = groups.get(k) else {
            log::error!(
                "group {k} was to be named, and there are {} groups: nothing is named",
                groups.len()
            );
            return;
        };
        let name = group.name.map(str::to_owned);
        let Some(tab) = self.term.mux.tabs.get(group.front) else {
            log::error!(
                "group {k}'s front tab {} is not among the tabs",
                group.front
            );
            return;
        };
        self.open_name_field(Target::Group(tab.id), name.as_deref());
    }

    /// Begin naming `target`, the field holding `name` with the text
    /// cursor at its end. What was going on gives way first, as for
    /// an overlay: a field already open keeps its name (only Esc drops
    /// one), a find bar or completion menu closes, a setting being
    /// typed is kept, and a drag of any kind ends, as does a run of
    /// clicks: no press after the field makes one with a press before
    /// it. A hidden sidebar is shown, and a rail held open, for as
    /// long as the naming lasts.
    fn open_name_field(&mut self, target: Target, name: Option<&str>) {
        self.end_naming(Ended::Kept);
        self.dismiss_popup();
        self.leaving_settings();
        self.end_mouse_drag();
        self.let_go_of_edges();
        self.mouse.end_the_run();
        let mut editor = InputEditor::new();
        if let Some(name) = name {
            editor.insert_str(name);
        }
        self.sidebar.naming = Some(Naming {
            target,
            editor,
            showed_sidebar: !self.sidebar.visible,
        });
        if !self.sidebar.visible {
            self.toggle_sidebar();
        }
        self.aim_rail();
        self.hover_under_pointer();
        self.correct_block_hover();
        self.update_sidebar();
        self.view.request_redraw();
    }

    /// Where what is being named is now. `None` with no naming, and
    /// when it is gone.
    pub(in crate::app) fn named_now(&self) -> Option<Named> {
        let naming = self.sidebar.naming.as_ref()?;
        place_of(&self.term.mux, naming.target)
    }

    /// An action asked for while a name is being typed, by a menu item
    /// with no key or by the palette: true, it is taken. A paste goes
    /// into the field; anything else does nothing, but Quit, which
    /// drops the name and goes on (false: run it).
    pub(super) fn action_while_naming(&mut self, action: Action) -> bool {
        if action.is_quit() {
            self.end_naming(Ended::Dropped);
            return false;
        }
        if action.pastes() {
            self.paste_into_name();
        }
        true
    }

    /// End the naming, if one is open: `how` says whether the name is
    /// stored. What gave way to it is put back: a sidebar shown for it
    /// is hidden again, and a rail held open for it closes unless the
    /// pointer is on it.
    pub(in crate::app) fn end_naming(&mut self, how: Ended) {
        let place = self.named_now();
        let Some(naming) = self.sidebar.naming.take() else {
            return;
        };
        log::info!("the naming of {:?} ended: {how:?}", naming.target);
        if how == Ended::Kept {
            self.store_name(place, naming.text());
        }
        if naming.showed_sidebar && self.sidebar.visible {
            self.toggle_sidebar();
        }
        self.aim_rail();
        self.update_sidebar();
        self.hover_under_pointer();
        self.correct_block_hover();
        self.view.request_redraw();
    }

    /// Store `text` as the name of what is at `place`: an empty one
    /// gives back the default. The window's title and the saved
    /// session follow.
    fn store_name(&mut self, place: Option<Named>, text: &str) {
        let name = Some(text.to_owned());
        let stored = match place {
            Some(Named::Tab(index)) => self.term.mux.name_tab(index, name),
            Some(Named::Group(k)) => self.term.mux.name_group(k, name),
            None => false,
        };
        if !stored {
            log::error!("a name was kept for {place:?}, and the tabs did not take it");
            return;
        }
        self.apply_focused_title();
        let now = self.now();
        self.term.session_changed(now);
    }

    /// A press of any button while a name is typed: the naming's,
    /// wherever it lands, and its release too. On the row being named
    /// it does nothing (no text cursor by the pointer, in this
    /// version). Anywhere else, the part of a field that reaches out
    /// over the panes too, it keeps the name and does nothing more
    /// (only Esc drops a name): ending the naming can move what lies
    /// under the pointer (one group's row goes, a sidebar shown for it
    /// hides), and the press would land on what was not pressed. It is
    /// no click: it is not counted in a run of them.
    pub(in crate::app) fn press_while_naming(&mut self, left: bool) {
        self.mouse.swallow_release |= left;
        let at = self.mouse.last_cursor_pos;
        let drawn = self.sidebar.last_drawn.as_ref();
        let field = drawn.and_then(|(list, ..)| list.name_field.as_ref().map(|field| field.row));
        let on_field =
            field.is_some() && self.mouse.in_window && self.row_at_pixel(at.x, at.y) == field;
        if !on_field {
            self.end_naming(Ended::Kept);
        }
    }

    /// The config file, read again, has just shown or hidden the
    /// sidebar, or switched its rail (`made_rail`: on). A sidebar the
    /// file shows is the file's, and stays when the naming ends. One
    /// it hides, or makes a rail (which starts closed), takes the field
    /// from sight: the naming ends and nothing is stored, as for any
    /// field gone out of sight.
    pub(in crate::app) fn naming_after_reload(&mut self, made_rail: bool) {
        let shown = self.sidebar.visible;
        let Some(naming) = &mut self.sidebar.naming else {
            return;
        };
        naming.showed_sidebar &= !shown;
        if shown && !made_rail {
            return;
        }
        log::info!(
            "{:?} was being named, and the config file took the field from sight: nothing is stored",
            naming.target
        );
        self.end_naming(Ended::Dropped);
    }

    /// What is being named has gone (its shell exited): the field
    /// closes and nothing is stored. Every close of a tab ends in a
    /// redraw of the sidebar, which asks this first.
    pub(in crate::app) fn drop_naming_of_what_is_gone(&mut self) {
        let Some(naming) = &self.sidebar.naming else {
            return;
        };
        if self.named_now().is_none() {
            log::info!(
                "{:?} was being named and is gone: nothing is stored",
                naming.target
            );
            self.end_naming(Ended::Dropped);
        }
    }

    /// The field drawn last, in row `field` (`None`: none), is not
    /// where it can be seen: its row is past the window's foot, or (a
    /// mistake) what is being named has no row. No one types into a
    /// field they cannot see: the naming ends and nothing is stored.
    pub(in crate::app) fn drop_naming_out_of_sight(&mut self, field: Option<usize>) {
        let Some(naming) = &self.sidebar.naming else {
            return;
        };
        let target = naming.target;
        let Some(row) = field else {
            log::error!("{target:?} is being named and has no row: nothing is stored");
            return self.end_naming(Ended::Dropped);
        };
        let drawn = self.view.renderer.as_ref().map(|r| r.sidebar_row_rect(row));
        if matches!(drawn, Some(None)) {
            log::info!("{target:?} is being named in row {row}, past the foot: nothing is stored");
            self.end_naming(Ended::Dropped);
        }
    }
}

/// Where `target` is among the tabs and groups of `mux`, if it is
/// there still.
fn place_of(mux: &MuxState, target: Target) -> Option<Named> {
    let (Target::Tab(id) | Target::Group(id)) = target;
    let index = mux.tabs.iter().position(|tab| tab.id == id)?;
    match target {
        Target::Tab(_) => Some(Named::Tab(index)),
        Target::Group(_) => {
            let k = mux
                .groups()
                .iter()
                .position(|group| group.tabs.contains(&index));
            if k.is_none() {
                log::error!("tab {id} holds a group being named, and no group holds it");
            }
            k.map(Named::Group)
        }
    }
}
