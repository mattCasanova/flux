use flux_keys::Action;

use crate::MenuConfig;

pub(crate) struct MenuBar;

pub(crate) fn install<P>(_config: &MenuConfig, _picked: P) -> MenuBar
where
    P: Fn(Action) + Send + Sync + 'static,
{
    MenuBar
}
