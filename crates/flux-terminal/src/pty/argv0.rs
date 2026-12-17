//! A program's name, read out of the arguments it was started with.

/// The last path component of `argv0`, if any.
#[cfg(unix)]
pub(super) fn base_name(argv0: &str) -> Option<String> {
    let name = argv0.rsplit('/').next()?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `argv[0]` out of a `KERN_PROCARGS2` block: a native-endian argc,
/// the executable's path, NUL padding, then the arguments, each
/// NUL-terminated.
#[cfg(any(target_os = "macos", test))]
pub(super) fn argv0_from_procargs(block: &[u8]) -> Option<String> {
    let header = size_of::<libc::c_int>();
    let argc = libc::c_int::from_ne_bytes(block.get(..header)?.try_into().ok()?);
    if argc < 1 {
        // No arguments: what follows the path is the environment.
        return None;
    }
    let rest = block.get(header..)?;
    let path_end = rest.iter().position(|b| *b == 0)?;
    let rest = rest.get(path_end..)?;
    let arg_start = rest.iter().position(|b| *b != 0)?;
    let arg = rest.get(arg_start..)?.split(|b| *b == 0).next()?;
    Some(String::from_utf8_lossy(arg).into_owned())
}
