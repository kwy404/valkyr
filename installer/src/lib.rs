//! valkyr-installer: a small, branded, user mode installer for valkyr.
//!
//! It downloads release files from GitHub Releases (or reads an adjacent
//! payload folder), verifies the ed25519 signature of the release manifest
//! with a key compiled into the binary, checks the SHA-256 of every file,
//! and records what it installed in a receipt so that repair, update and
//! uninstall touch exactly those files. It never installs drivers or
//! services and never needs administrator rights.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod art;
#[doc(hidden)]
pub mod demo;
pub mod engine;
pub mod gfx;
pub mod hex;
pub mod i18n;
pub mod keys;
pub mod manifest;
pub mod platform;
pub mod png;
pub mod receipt;
pub mod source;
#[doc(hidden)]
pub mod testutil;
pub mod ui;

/// Re-export of the drawing library used by the art helpers.
pub use tiny_skia;
