//! Beam Forge Simulator in egui: a spike (#62) to measure egui against the
//! Svelte simulator (`simulator/`). The emulator host (clock, TCP link,
//! launch mode, burn and inspector stores) is `bf-sim-host`, shared with the
//! Tauri app; this crate is only the window.

pub mod app;
pub mod bench;
pub mod burn;
pub mod burn_view;
pub mod export;
pub mod faults;
pub mod format;
pub mod inspector_view;
pub mod protocol;

use bf_sim_host::link::DEFAULT_PORT;

/// `BF_SIM_PORT` overrides the default port, e.g. to run two simulators.
pub fn initial_port() -> u16 {
    std::env::var("BF_SIM_PORT")
        .ok()
        .and_then(|port| port.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}
