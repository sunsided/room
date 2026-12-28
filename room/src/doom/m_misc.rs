//! Rust port of vendor/doomgeneric/m_misc.c.
//!
//! String helpers for code that still works with C strings: copying into and
//! formatting fixed-size buffers, reading numbers, lump names from file names,
//! and `i_error!`. File access and the other string helpers of the C file are
//! covered by the standard library.

#![allow(non_snake_case)]

use std::ffi::{c_char, c_int, CStr};

use crate::types::Boolean;

/// Reads `text` as a hexadecimal (`0x`), octal (leading `0`) or decimal
/// number. Corresponds to `M_StrToInt` in `m_misc.c`.
pub fn str_to_int(text: &CStr) -> Option<c_int> {
    let mut value: c_int = 0;
    [c" 0x%x", c" 0X%x", c" 0%o", c" %d"]
        .iter()
        // SAFETY: both strings end in a NUL, and every format reads one `int`.
        .any(|format| unsafe { libc::sscanf(text.as_ptr(), format.as_ptr(), &raw mut value) } == 1)
        .then_some(value)
}

/// Turns the file name in `path` into a lump name: upper case, without
/// directory and extension, at most 8 characters, filled up with zeros.
///
/// Longer names are cut off with a warning. Corresponds to
/// `M_ExtractFileBase` in `m_misc.c`.
pub fn extract_file_base(path: &CStr) -> [c_char; 8] {
    let path = path.to_bytes();
    let file = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
    let base = file.split(|&b| b == b'.').next().unwrap_or(file);

    let mut name = [0; 8];
    for (dst, src) in name.iter_mut().zip(base) {
        *dst = src.to_ascii_uppercase() as c_char;
    }
    if base.len() > name.len() {
        eprintln!(
            "Warning: Truncated '{}' lump name to '{}'.",
            String::from_utf8_lossy(base),
            String::from_utf8_lossy(&base[..name.len()]).to_ascii_uppercase()
        );
    }
    name
}

/// `strlcpy`-style copy: writes at most `dest_size - 1` bytes plus a NUL.
///
/// Returns `TRUE` if the entire source string fit, `FALSE` if it was
/// truncated (or if `dest_size == 0`). Mirrors OpenBSD `strlcpy` semantics.
#[no_mangle]
pub extern "C" fn M_StringCopy(dest: *mut c_char, src: *const c_char, dest_size: usize) -> Boolean {
    unsafe {
        if dest_size >= 1 {
            *dest.add(dest_size - 1) = 0;
            libc::strncpy(dest, src, dest_size - 1);
        } else {
            return Boolean::FALSE;
        }
        let len = libc::strlen(dest);
        Boolean::from(*src.add(len) == 0)
    }
}

/// Fill a `[c_char; N]` buffer using Rust format syntax.
///
/// Text that does not fit is cut off; the buffer always ends in a NUL.
#[macro_export]
macro_rules! c_write {
    ($buf:expr, $fmt:literal $(, $arg:expr)* $(,)?) => {{
        let ptr = ::std::ptr::addr_of_mut!($buf);
        let s = ::std::format!($fmt $(, $arg)*);
        #[allow(unused_unsafe)]
        unsafe { $crate::doom::m_misc::write_c_buf_ptr(ptr, &s) }
    }};
}

/// Format a message and call `I_Error`, which exits the process.
///
/// The `CString` is a temporary; it is valid for the duration of the call
/// because `I_Error` never returns. Panics if the formatted string contains
/// an interior null byte (game strings never embed `\0`).
#[doc(alias = "I_Error")]
#[doc(alias = "I_ErrorV")]
#[macro_export]
macro_rules! i_error {
    ($fmt:literal $(, $arg:expr)* $(,)?) => {
        $crate::doom::i_system::I_Error(
            ::std::ffi::CString::new(::std::format!($fmt $(, $arg)*))
                .unwrap()
                .as_ptr()
        )
    };
}

/// Writes a Rust `&str` into a `*mut [c_char; N]` buffer with truncation
/// and NUL termination.
///
/// Intended to be invoked by the `c_write!` macro via
/// `addr_of_mut!`, which avoids creating a `&mut` reference to a mutable
/// static. Bytes beyond the `N - 1` boundary are dropped; the final slot is
/// always set to `0`.
///
/// # Safety
///
/// `ptr` must be a valid, properly aligned pointer to an array of `N`
/// `c_char`s for the duration of the call. Aliasing rules must be observed
/// by the caller: no other `&` or `&mut` reference to the buffer may exist
/// during the call.
pub(crate) unsafe fn write_c_buf_ptr<const N: usize>(ptr: *mut [c_char; N], s: &str) {
    // SAFETY: ptr is valid for N c_chars; obtained via addr_of_mut! to avoid
    // creating a reference to a mutable static.
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr.cast::<c_char>(), N) };
    write_c_buf(slice, s);
}

/// Copy `s` into the `c_char` slice `buf`, truncating and NUL-terminating.
///
/// Writes at most `buf.len() - 1` bytes from `s`, then stores `0` in the
/// next slot. If `buf` is empty, the call is a no-op (no panic, no write).
pub(crate) fn write_c_buf(buf: &mut [c_char], s: &str) {
    if buf.is_empty() {
        return;
    }
    let n = s.len().min(buf.len() - 1);
    for (dst, src) in buf[..n].iter_mut().zip(s.bytes()) {
        *dst = src as c_char;
    }
    buf[n] = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    // -----------------------------------------------------------------------
    // M_StringCopy
    // -----------------------------------------------------------------------

    /// Copy fits exactly within the destination - returns `TRUE` and the
    /// full source string is present.
    #[test]
    fn test_string_copy_fits() {
        let src = CString::new("Hello").unwrap();
        let mut dest: Vec<c_char> = vec![0; 10];
        let result = M_StringCopy(dest.as_mut_ptr(), src.as_ptr(), dest.len());
        assert_eq!(result, Boolean::TRUE);
        let cstr = unsafe { CStr::from_ptr(dest.as_ptr()) };
        assert_eq!(cstr.to_str().unwrap(), "Hello");
    }

    /// Copy is truncated to `dest_size - 1` bytes - returns `FALSE` and
    /// the destination is NUL-terminated.
    #[test]
    fn test_string_copy_truncation() {
        let src = CString::new("Hello, World!").unwrap();
        let mut dest: Vec<c_char> = vec![0; 6];
        let result = M_StringCopy(dest.as_mut_ptr(), src.as_ptr(), dest.len());
        assert_eq!(result, Boolean::FALSE);
        let cstr = unsafe { CStr::from_ptr(dest.as_ptr()) };
        assert_eq!(cstr.to_str().unwrap(), "Hello");
    }

    // -----------------------------------------------------------------------
    // write_c_buf
    // -----------------------------------------------------------------------

    /// `write_c_buf` copies the string verbatim when it fits.
    #[test]
    fn test_write_c_buf_fits() {
        let mut buf: [c_char; 16] = [0; 16];
        write_c_buf(&mut buf, "hello");
        let s = unsafe { CStr::from_ptr(buf.as_ptr()).to_str().unwrap() };
        assert_eq!(s, "hello");
    }

    /// Boundary case: `s.len() == buf.len() - 1` writes the whole source
    /// and stores the NUL in the final slot.
    #[test]
    fn test_write_c_buf_exact_fit() {
        // s.len() == buf.len() - 1: no truncation, null at last position
        let mut buf: [c_char; 6] = [0; 6];
        write_c_buf(&mut buf, "hello");
        let s = unsafe { CStr::from_ptr(buf.as_ptr()).to_str().unwrap() };
        assert_eq!(s, "hello");
        assert_eq!(buf[5], 0);
    }

    /// Truncation case: extra source bytes are dropped, NUL terminator
    /// stored at `buf[len - 1]`.
    #[test]
    fn test_write_c_buf_truncates() {
        // s.len() > buf.len() - 1: truncated, null at buf[len-1]
        let mut buf: [c_char; 4] = [0; 4];
        write_c_buf(&mut buf, "hello");
        let s = unsafe { CStr::from_ptr(buf.as_ptr()).to_str().unwrap() };
        assert_eq!(s, "hel");
        assert_eq!(buf[3], 0);
    }

    /// Empty source writes a single NUL terminator at `buf[0]`.
    #[test]
    fn test_write_c_buf_empty_str() {
        let mut buf: [c_char; 8] = [0x42; 8];
        write_c_buf(&mut buf, "");
        assert_eq!(buf[0], 0);
    }

    /// Zero-length destination: the helper exits without panicking and
    /// without writing.
    #[test]
    fn test_write_c_buf_empty_buf() {
        // zero-length buffer: no panic, no write
        let mut buf: [c_char; 0] = [];
        write_c_buf(&mut buf, "hello"); // must not panic
    }

    // -----------------------------------------------------------------------
    // str_to_int / extract_file_base
    // -----------------------------------------------------------------------

    /// Numbers are read as decimal, hexadecimal or octal; other text is not.
    #[test]
    fn numbers_are_parsed_like_in_c() {
        for (text, value) in [
            (c"42", Some(42)),
            (c" -7", Some(-7)),
            (c"0", Some(0)),
            (c"0x1f", Some(31)),
            (c"0X1F", Some(31)),
            (c"0xffffffff", Some(-1)),
            (c"017", Some(15)),
            (c"08", Some(8)),
            (c"abc", None),
            (c"", None),
        ] {
            assert_eq!(str_to_int(text), value, "{text:?}");
        }
    }

    /// A lump name is the upper-case file name without directory and
    /// extension, cut to 8 characters.
    #[test]
    fn lump_names_come_from_file_names() {
        let name = |path: &CStr| extract_file_base(path).map(|c| c as u8);
        assert_eq!(&name(c"demo1.lmp"), b"DEMO1\0\0\0");
        assert_eq!(&name(c"/tmp/a.b/run.x.lmp"), b"RUN\0\0\0\0\0");
        assert_eq!(&name(c"exactly8.lmp"), b"EXACTLY8");
        assert_eq!(&name(c"muchtoolong.lmp"), b"MUCHTOOL");
        assert_eq!(&name(c"noext"), b"NOEXT\0\0\0");
    }
}
