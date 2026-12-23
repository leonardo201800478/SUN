//! Host-side input and output adapters for SUN V2.
//!
//! This crate deliberately does not depend on CHRONOS or any emulated device.
//! It transports produced video/audio data and reports host input snapshots;
//! it never advances virtual time or writes emulated I/O ports.

pub mod audio;
pub mod input;
pub mod video;
