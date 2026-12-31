use crate::constants::{Action, NUMBERED_TABS};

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
// is a row there and an arm in the engine's switch on `Action`
// (`actions::run`), which the compiler asks for.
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

impl Action {
    // Its tab's place in the list, of an action that goes to a numbered tab.
    #[must_use]
    pub fn numbered_tab(self) -> Option<usize> {
        NUMBERED_TABS.iter().position(|numbered| *numbered == self)
    }
}

// The groups the command palette and the shortcut sheet list actions
// under, in the old Flux's order. A group comes with its first action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Tabs,
    Panes,
    Edit,
    View,
    Scroll,
    Blocks,
    NumberedTabs,
}
