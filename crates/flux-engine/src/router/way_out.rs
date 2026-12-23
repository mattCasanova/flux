use super::State;

// Every way out comes through here, so this is where Flux will ask
// first while a program runs.
pub(super) fn quit(state: &mut State) {
    log::info!("quitting");
    state.quitting = true;
}
