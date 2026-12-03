//! One `bf-sim` GRBL controller on a real-time clock, reachable over a TCP
//! "fake USB" link, with what a simulator window shows of it. No UI here:
//! the Tauri simulator (`simulator/src-tauri`) and the egui one
//! (`simulator-egui`) are both thin windows over this crate. The clock is in
//! [`machine`] and the link in [`link`]. [`launch`] covers running as Beam
//! Forge's built-in simulator.

pub mod burn;
pub mod inspector;
pub mod launch;
pub mod link;
pub mod machine;
