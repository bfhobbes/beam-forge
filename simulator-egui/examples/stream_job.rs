//! Streams a synthetic laser job to a running simulator (either app), so the
//! burn view has a known number of segments to draw for the #62 frame-time
//! measurements.
//!
//! ```sh
//! cargo run --release -p bf-simulator-egui --example stream_job -- [address] [lines]
//! ```
//!
//! Defaults: `127.0.0.1:23232`, 620 lines. Each `G1` line burns one 3 mm
//! stroke of a zigzag hatch with varying `M4` power; bf-sim traces motion in
//! 10 ms steps, so 620 lines make a little over 10k burn view segments. Set the simulator's
//! speed to Instant first, or the job runs in real time. Sends a line, waits
//! for its `ok`/`error:N` (no character counting: simple, and fast enough at
//! Instant speed).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::time::Instant;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let address = args.next().unwrap_or_else(|| "127.0.0.1:23232".into());
    let lines: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(620);

    let stream = TcpStream::connect(&address)?;
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    // Connecting resets the controller: wait for its banner.
    let mut line = String::new();
    while !line.starts_with("Grbl ") {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(std::io::Error::other("connection closed before the banner"));
        }
        line = line.trim_start().to_string();
    }

    let mut job = vec![
        "G21 G90".to_string(),
        "M4 S0".to_string(),
        "G0 X10 Y10".to_string(),
    ];
    // Rows of 100 zigzag segments, 3 mm apart in X, rows 3 mm apart in Y.
    for n in 0..lines {
        let row = n / 100;
        let column = n % 100;
        let x = 10.0 + 3.0 * (column + 1) as f64;
        let y = 10.0 + 3.0 * row as f64 + if column % 2 == 0 { 1.5 } else { 0.0 };
        let power = 100 + (n * 37) % 900;
        job.push(format!("G1 X{x:.2} Y{y:.2} F6000 S{power}"));
    }
    job.push("M5".into());

    let started = Instant::now();
    let (mut ok, mut errors) = (0, 0);
    for command in &job {
        writer.write_all(command.as_bytes())?;
        writer.write_all(b"\n")?;
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                return Err(std::io::Error::other("connection closed mid-job"));
            }
            let reply = line.trim();
            if reply == "ok" {
                ok += 1;
                break;
            }
            if reply.starts_with("error:") || reply.starts_with("ALARM:") {
                errors += 1;
                eprintln!("{command} -> {reply}");
                break;
            }
        }
    }
    println!(
        "Streamed {} lines to {address} in {:.1} s: {ok} ok, {errors} errors",
        job.len(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
