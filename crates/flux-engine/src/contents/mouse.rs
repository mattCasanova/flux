use flux_keys::MouseDid;
use flux_mux::PaneId;
use flux_paneframe::Spot;

use super::Contents;

// What the mouse did over a pane's rows. The first is true where it is
// the program's there, and the second when what is drawn changed.
// With no place said, it is where the program was last told the mouse was.
pub(crate) fn tell(
    contents: &mut Contents,
    pane: PaneId,
    did: MouseDid,
    at: Option<Spot>,
) -> (bool, bool) {
    let content = contents.panes.get_mut(&pane);
    content.map_or((false, false), |content| content.mouse(did, at))
}
