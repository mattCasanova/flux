//! Tests of the config, with the shipped config they start from.

use super::*;

mod accessibility;
mod edit;
mod scrollback;
mod shell;
mod theme;
mod usable;

fn shipped() -> FluxConfig {
    toml::from_str(DEFAULT_CONFIG_TOML).unwrap()
}
