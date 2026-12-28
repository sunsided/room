//! Command-line arguments of the game. Replaces `vendor/doomgeneric/m_argv.c`.
//!
//! The arguments are set once at startup by [`set_args`], which also expands
//! `@file` arguments. They stay valid for the rest of the program, so the engine
//! may keep pointers to them.

use crate::i_error;
use std::ffi::{CStr, CString};
use std::sync::OnceLock;

/// The program name followed by its arguments.
static ARGS: OnceLock<Vec<CString>> = OnceLock::new();

/// Set the command line, including the program name. Only the first call counts.
pub fn set_args(args: Vec<CString>) {
    let _ = ARGS.set(expand_response_files(args));
}

/// Whether `flag` is on the command line. Upper and lower case are the same.
pub fn has_arg(flag: &str) -> bool {
    args_after(flag, 0).is_some()
}

/// The argument that follows `flag`.
pub fn arg_value(flag: &str) -> Option<&'static CStr> {
    Some(args_after(flag, 1)?[0].as_c_str())
}

/// Everything that follows `flag`, if that is at least `min` arguments.
pub fn args_after(flag: &str, min: usize) -> Option<&'static [CString]> {
    find(ARGS.get()?, flag, min)
}

/// Implements [`args_after`] for the given command line.
fn find<'a>(args: &'a [CString], flag: &str, min: usize) -> Option<&'a [CString]> {
    let i = args
        .iter()
        .skip(1)
        .position(|arg| arg.to_bytes().eq_ignore_ascii_case(flag.as_bytes()))?;
    let rest = &args[i + 2..];
    (rest.len() >= min).then_some(rest)
}

/// Replace every `@file` argument with the arguments in that file. A file that
/// cannot be read is reported and its argument is kept, as in C.
fn expand_response_files(args: Vec<CString>) -> Vec<CString> {
    let mut expanded = Vec::with_capacity(args.len());
    for (i, arg) in args.into_iter().enumerate() {
        let name = match arg.to_bytes().strip_prefix(b"@") {
            Some(name) if i > 0 => String::from_utf8_lossy(name).into_owned(),
            _ => {
                expanded.push(arg);
                continue;
            }
        };
        match std::fs::read(&name) {
            Ok(content) => {
                println!("Found response file {name}!");
                match split_response(&content) {
                    Some(words) => expanded.extend(words),
                    None => i_error!("Quotes unclosed in response file '{}'", name),
                }
            }
            Err(_) => {
                println!("No such response file!");
                expanded.push(arg);
            }
        }
    }
    expanded
}

/// Split the content of a response file at white space. Text in double quotes is
/// one argument. Returns `None` if a quote is not closed on its line.
fn split_response(content: &[u8]) -> Option<Vec<CString>> {
    let mut words = Vec::new();
    let mut rest = content.trim_ascii_start();
    while !rest.is_empty() {
        let (word, tail) = if let Some(quoted) = rest.strip_prefix(b"\"") {
            let end = quoted.iter().position(|&b| b == b'"' || b == b'\n')?;
            if quoted[end] == b'\n' {
                return None;
            }
            (&quoted[..end], &quoted[end + 1..])
        } else {
            let end = rest.iter().position(u8::is_ascii_whitespace);
            rest.split_at(end.unwrap_or(rest.len()))
        };
        // A C string ends at the first zero byte.
        let word = word.split(|&b| b == 0).next().unwrap_or_default();
        words.push(CString::new(word).unwrap_or_default());
        rest = tail.trim_ascii_start();
    }
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a command line from string literals.
    fn args(list: &[&str]) -> Vec<CString> {
        list.iter().map(|a| CString::new(*a).unwrap()).collect()
    }

    /// Flags ignore case, never match the program name and need enough values.
    #[test]
    fn flags_are_found_with_their_values() {
        let line = args(&["-fast", "-WARP", "1", "2", "-skill"]);
        assert_eq!(find(&line, "-warp", 1), Some(&line[2..]));
        assert_eq!(find(&line, "-warp", 4), None);
        assert_eq!(find(&line, "-skill", 0), Some(&line[5..]));
        assert_eq!(find(&line, "-skill", 1), None);
        assert_eq!(find(&line, "-fast", 0), None);
    }

    /// Quoted text stays together, and a quote must end on its line.
    #[test]
    fn response_files_are_split_into_words() {
        assert_eq!(
            split_response(b" -file \"my maps.wad\"\n-warp 1\t2").unwrap(),
            args(&["-file", "my maps.wad", "-warp", "1", "2"])
        );
        assert_eq!(split_response(b"  \n").unwrap(), args(&[]));
        assert_eq!(split_response(b"\"open\n\""), None);
        assert_eq!(split_response(b"\"open"), None);
    }

    /// The C version had room for only 100 arguments.
    #[test]
    fn response_files_may_be_long() {
        let path = std::env::temp_dir().join(format!("room-response-{}", std::process::id()));
        std::fs::write(&path, "x ".repeat(500)).unwrap();
        let line = args(&["room", &format!("@{}", path.display()), "-fast"]);
        let expanded = expand_response_files(line);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(expanded.len(), 502);
        assert_eq!(expanded.last(), args(&["-fast"]).last());
    }
}
