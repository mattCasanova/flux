use super::{State, pointer, scene};
use crate::handed::Handed;
use crate::over::Thing;

// A rail is open while the pointer is on it. A pointer that a part
// holds is that part's: a gap dragged across a rail does not open it.
// A tab's menu holds it open for as long as the menu is: it hangs from
// the tab's row, which must not slide away under it (Matt, 2026-12-28).
// What else holds it open is the sidebar's own to know. True when it
// set off, or turned round.
pub(super) fn aim(state: &mut State, handed: Handed<'_>) -> bool {
    let pointed_at =
        pointer::free_pointer(state).is_some_and(|at| scene::on_the_sidebar(state, handed, at));
    let has_a_menu = matches!(state.over.hung_of(), Some(Thing::Tab(_)));
    state.sidebar.aim(pointed_at || has_a_menu, handed.now)
}
