//! Shared types used across the codebase.
//!
//! This module provides Rust-native wrappers and type aliases for C ABI types
//! that the ported code still uses.  Keeping
//! them here — rather than inside individual port modules — means the types are
//! available to any module without creating circular imports through `doom::`.
//!
//! # Types
//!
//! | Type | C origin | Notes |
//! |------|----------|-------|
//! | [`Boolean`] | `typedef unsigned int boolean` (`doomtype.h`) | Three-state: `FALSE`, `TRUE`, `UNDEF` |

mod c_enum;
mod doom_bool;

pub(crate) use c_enum::c_enum;
pub use doom_bool::Boolean;
