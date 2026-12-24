use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;
use std::sync::Arc;

use pty_process::blocking::Command;

use crate::error::{StartError, io_error};
use crate::open::open;
use crate::pty::Pty;
use crate::sides::{PtyReader, PtyWriter};
use crate::size::PtySize;

// What to start on a new PTY, as plain values.
#[derive(Clone, Copy, Debug)]
pub struct Start<'a> {
    pub program: &'a Path,
    // The name the program is started under, where that is not its
    // path: a login shell's `-zsh`.
    pub arg0: Option<&'a OsStr>,
    pub arguments: &'a [OsString],
    // Taken out of the environment the program is handed, which is
    // otherwise Flux's own, and then set in it: of a name in both,
    // the value set stands.
    pub unset: &'a [OsString],
    pub set: &'a [(OsString, OsString)],
    // None leaves the program where Flux itself is.
    pub folder: Option<&'a Path>,
    pub size: PtySize,
}

// A program running on a PTY, as three values that can each go to a
// thread of its own: what reads it, what writes to it, and the PTY
// itself, which is told a size and hangs the program up when it is
// dropped.
//
// Whoever takes the reader reads it to its end, and goes on once
// the PTY is dropped: on a Mac a program cannot finish ending while
// its PTY holds what nobody reads.
#[derive(Debug)]
pub struct Started {
    pub pty: Pty,
    pub reader: PtyReader,
    pub writer: PtyWriter,
}

// The program is the leader of a session of its own, with the PTY
// as its controlling terminal: the library does both between the
// fork and the exec. The PTY has its size before the program
// starts, so the program never sees another.
pub fn start(start: &Start<'_>) -> Result<Started, StartError> {
    if let Some(refused) = folder_at_fault(start) {
        return Err(refused);
    }
    let (master, programs_side) = open()?;
    master
        .resize(start.size.told())
        .map_err(|error| StartError::NoSize(io_error(error)))?;
    let child = command(start).spawn(programs_side).map_err(|error| {
        // It may have gone since, and a start in it then fails as one
        // of a program that is not there does.
        folder_at_fault(start).unwrap_or_else(|| not_started(start.program, io_error(error)))
    })?;
    let master = Arc::new(master);
    Ok(Started {
        pty: Pty::new(Arc::clone(&master), child),
        reader: PtyReader::new(Arc::clone(&master)),
        writer: PtyWriter::new(master),
    })
}

// Whoever may not enter a folder may not look up its `.` either, though
// they may see that it is a folder.
fn folder_at_fault(start: &Start<'_>) -> Option<StartError> {
    let folder = start.folder?;
    let can_be_entered = folder.join(".").is_dir();
    (!can_be_entered).then(|| StartError::NoFolder(folder.to_path_buf()))
}

fn command(start: &Start<'_>) -> Command {
    let mut command = Command::new(start.program).args(start.arguments);
    if let Some(arg0) = start.arg0 {
        command = command.arg0(arg0);
    }
    for name in start.unset {
        command = command.env_remove(name);
    }
    for (name, value) in start.set {
        command = command.env(name, value);
    }
    if let Some(folder) = start.folder {
        command = command.current_dir(folder);
    }
    command
}

fn not_started(program: &Path, cause: io::Error) -> StartError {
    let program = program.to_path_buf();
    if cause.kind() == io::ErrorKind::NotFound {
        StartError::NoProgram(program)
    } else {
        StartError::NotStarted { program, cause }
    }
}
