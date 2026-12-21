#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionInfo {
    // Its name in the settings file's `[keys]`: `close_pane`.
    pub name: &'static str,
    // What a person calls it, in the menu and the command palette.
    pub label: &'static str,
    pub category: Category,
}

// The old Flux's one table of actions: a row in `constants.rs` is the
// only place an action is declared, and the enum, the list of all of
// them, their names, labels and groups all come from it. A new action
// is a row there and an arm in `State::run`, which the compiler asks
// for.
macro_rules! actions {
    ($(
        $category:ident: $category_label:literal {
            $( $variant:ident => $name:literal, $label:literal; )*
        }
    )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Action {
            $( $( $variant, )* )*
        }

        impl Action {
            pub const ALL: &'static [Self] = &[ $( $( Self::$variant, )* )* ];

            #[must_use]
            pub const fn info(self) -> $crate::action::ActionInfo {
                match self {
                    $( $( Self::$variant => $crate::action::ActionInfo {
                        name: $name,
                        label: $label,
                        category: $crate::action::Category::$category,
                    }, )* )*
                }
            }

            #[must_use]
            pub const fn name(self) -> &'static str {
                self.info().name
            }

            #[must_use]
            pub const fn label(self) -> &'static str {
                self.info().label
            }

            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|action| action.name() == name)
            }
        }

        impl $crate::action::Category {
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self {
                    $( Self::$category => $category_label, )*
                }
            }
        }
    };
}

pub(crate) use actions;

// The groups the command palette and the shortcut sheet list actions
// under, in the old Flux's order. A group comes with its first action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Tabs,
    Panes,
    View,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use crate::Action;

    #[test]
    fn every_action_has_its_own_name_and_label() {
        let mut names = HashSet::new();
        let mut labels = HashSet::new();
        for action in Action::ALL {
            let info = action.info();
            assert!(names.insert(info.name), "two actions are {}", info.name);
            assert!(labels.insert(info.label), "two actions are {}", info.label);
            assert!(!info.label.is_empty() && !info.category.label().is_empty());
        }
    }

    #[test]
    fn names_are_snake_case_as_the_settings_file_spells_them() {
        for action in Action::ALL {
            let name = action.name();
            assert!(
                name.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{name}"
            );
        }
    }

    #[test]
    fn an_action_is_found_by_its_name_and_nothing_else_is() {
        for action in Action::ALL {
            assert_eq!(Action::from_name(action.name()), Some(*action));
        }
        for unknown in ["", "nope", "Close_pane", " close_pane", "close_pane "] {
            assert_eq!(Action::from_name(unknown), None, "{unknown:?}");
        }
    }

    // A name in someone's settings file must keep meaning what it did.
    #[test]
    fn the_names_stay_as_the_old_flux_spelled_them() {
        assert_eq!(Action::NewTab.name(), "new_tab");
        assert_eq!(Action::CloseTab.name(), "close_tab");
        assert_eq!(Action::NextTab.name(), "next_tab");
        assert_eq!(Action::PrevTab.name(), "prev_tab");
        assert_eq!(Action::SplitRight.name(), "split_right");
        assert_eq!(Action::SplitDown.name(), "split_down");
        assert_eq!(Action::ClosePane.name(), "close_pane");
        assert_eq!(Action::FocusPaneLeft.name(), "focus_pane_left");
        assert_eq!(Action::FocusPaneRight.name(), "focus_pane_right");
        assert_eq!(Action::FocusPaneUp.name(), "focus_pane_up");
        assert_eq!(Action::FocusPaneDown.name(), "focus_pane_down");
        assert_eq!(Action::ToggleSidebar.name(), "toggle_sidebar");
        assert_eq!(Action::Quit.name(), "quit");
        assert_eq!(Action::ALL.len(), 13, "a new action? add its name here");
    }
}
