// Prevents an additional console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::time::Duration;

use bf_sim_host::launch;
use bf_sim_host::link::Host;
use bf_sim_host::machine::Preset;
use bf_simulator_egui::app::SimApp;
use bf_simulator_egui::bench::Bench;
use bf_simulator_egui::format::SPEEDS;
use bf_simulator_egui::initial_port;
use eframe::egui::{self, ViewportCommand};
use eframe::{CreationContext, Renderer};

/// How long the window may take to close after the app closes our stdin.
const CLOSE_GRACE: Duration = Duration::from_secs(3);

fn main() -> eframe::Result {
    let launched = launch::launched_by_app(std::env::args().skip(1));
    // Launched by the app: a free port, so it never clashes with a simulator
    // the user started on the default port.
    let port = if launched { 0 } else { initial_port() };
    let host = Arc::new(Host::start(Preset::DiodeLaser.profile(), port));
    if launched {
        let _ = launch::announce(&host, &mut std::io::stdout().lock());
    }
    // For measurements: `BF_SIM_SPEED=instant` starts at that speed.
    let speed = std::env::var("BF_SIM_SPEED").ok();
    if let Some(speed) = SPEEDS
        .iter()
        .find(|(_, label)| Some(label.to_lowercase()) == speed)
    {
        host.with_machine(|machine, now| machine.set_speed(speed.0, now));
    }
    // wgpu first; OpenGL if wgpu can't start (no adapter, no surface).
    // `BF_SIM_RENDERER=glow` or `=wgpu` forces one.
    let renderers = match std::env::var("BF_SIM_RENDERER").as_deref() {
        Ok("glow") => vec![Renderer::Glow],
        Ok("wgpu") => vec![Renderer::Wgpu],
        _ => vec![Renderer::Wgpu, Renderer::Glow],
    };
    let mut result = Ok(());
    for renderer in renderers {
        result = run(renderer, host.clone(), launched);
        match &result {
            Ok(()) => break,
            Err(error) => {
                eprintln!("Beam Forge Simulator: the {renderer} renderer failed: {error}")
            }
        }
    }
    result
}

fn run(renderer: Renderer, host: Arc<Host>, launched: bool) -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_title("Beam Forge Simulator")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Beam Forge Simulator",
        options,
        Box::new(move |cc| {
            let name = renderer_name(cc);
            bf_egui_kit::install(&cc.egui_ctx);
            // For screenshots: `BF_SIM_THEME=light` or `=dark`; otherwise the system's.
            match std::env::var("BF_SIM_THEME").as_deref() {
                Ok("light") => cc.egui_ctx.set_theme(egui::Theme::Light),
                Ok("dark") => cc.egui_ctx.set_theme(egui::Theme::Dark),
                _ => {}
            }
            eprintln!("Beam Forge Simulator: rendering with {name}");
            if launched {
                // Close when the app that launched us closes our stdin, or
                // exits for any reason.
                let ctx = cc.egui_ctx.clone();
                std::thread::Builder::new()
                    .name("sim-stdin".into())
                    .spawn(move || {
                        launch::wait_for_close(std::io::stdin(), move || {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                            std::thread::sleep(CLOSE_GRACE);
                            std::process::exit(0);
                        })
                    })?;
            }
            let mut app = SimApp::new(host, name);
            if let Some(bench) = Bench::from_env() {
                app = app.with_bench(bench);
            }
            Ok(Box::new(app))
        }),
    )
}

/// The backend that started, e.g. `wgpu (Dx12)` or `glow (OpenGL)`.
fn renderer_name(cc: &CreationContext<'_>) -> String {
    if let Some(state) = &cc.wgpu_render_state {
        format!("wgpu ({:?})", state.adapter.get_info().backend)
    } else if cc.gl.is_some() {
        "glow (OpenGL)".to_string()
    } else {
        "unknown renderer".to_string()
    }
}
