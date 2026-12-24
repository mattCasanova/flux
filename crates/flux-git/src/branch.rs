use std::path::Path;

use crate::error::{Unread, What, of};
use crate::head::branch_in;
use crate::repository::Repository;

// The branch the repository a folder is in is on, as the old Flux read it.
// No program is run. None is a folder in no repository, or one that has
// gone.
//
// It waits on the disk for as long as the disk takes, which for a
// network's may be for ever.
pub fn branch(folder: &Path) -> Result<Option<Vec<u8>>, Unread> {
    let repository = Repository::of(folder)?;
    repository.map_or(Ok(None), |repository| {
        branch_in(&repository.head).map_err(of(What::Head))
    })
}
