// One kind of folder XDG names: the variable that moves it, where it
// is under home when the variable does not, and what Flux keeps there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    pub(crate) variable: &'static str,
    pub(crate) under_home: &'static str,
    pub(crate) holds: &'static str,
}

pub(crate) const CONFIG: Kind = Kind {
    variable: "XDG_CONFIG_HOME",
    under_home: ".config",
    holds: "settings",
};

pub(crate) const STATE: Kind = Kind {
    variable: "XDG_STATE_HOME",
    under_home: ".local/state",
    holds: "state",
};

pub(crate) const DATA: Kind = Kind {
    variable: "XDG_DATA_HOME",
    under_home: ".local/share",
    holds: "data",
};
