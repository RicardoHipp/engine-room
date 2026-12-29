//! Engine Room: Systemübersicht für den Zweitmonitor.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod model;
mod platform;
mod services;
mod ui;
mod window;

use std::path::PathBuf;
use std::time::Duration;

use app::backend::Sampler;
use platform::network_rights::GRANT_ARGUMENT;
use platform::shell::AUTOSTART_ARGUMENT;
use platform::window::InstanceLock;

const HELP: &str = "engine-room [--data-dir ORDNER] [--windowed] [--autostart] [--probe]";

fn main() {
    let mut data_directory = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Engine Room");
    let (mut windowed, mut autostart, mut probe) = (false, false, false);
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--data-dir" => data_directory = arguments.next().map(PathBuf::from).unwrap_or(data_directory),
            "--windowed" => windowed = true,
            AUTOSTART_ARGUMENT => autostart = true,
            "--probe" => probe = true,
            GRANT_ARGUMENT => {
                let code = platform::network_rights::grant(&arguments.next().unwrap_or_default());
                std::process::exit(code as i32);
            }
            _ => {
                println!("{HELP}");
                return;
            }
        }
    }
    if probe {
        print_measurements();
        return;
    }
    let data_directory = std::path::absolute(&data_directory).unwrap_or(data_directory);
    let instance_key = services::apps::path_hash(&data_directory, 12);
    // Eine zweite Instanz holt nur die erste nach vorn.
    let Some(_lock) = InstanceLock::acquire(&instance_key) else {
        return;
    };
    let options = window::Options { data_directory, instance_key, windowed, autostart };
    let result = window::run(options);
    platform::network_usage::stop();
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

/// Zwei Messungen im Abstand einer Sekunde als JSON, zum Vergleichen.
fn print_measurements() {
    let mut sampler = Sampler::new();
    sampler.sample();
    std::thread::sleep(Duration::from_secs(1));
    println!("{}", serde_json::to_string_pretty(&sampler.sample()).unwrap_or_default());
}
