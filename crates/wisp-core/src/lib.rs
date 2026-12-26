//! Core domain models, configuration, paths, internationalization, logging,
//! and auto-update state machine for **Wisp**.
//!
//! This crate intentionally carries zero UI or platform-window dependencies so
//! every domain invariant can be tested deterministically and fast.

pub mod config;
pub mod i18n;
pub mod logging;
pub mod model;
pub mod paths;
pub mod updater;
