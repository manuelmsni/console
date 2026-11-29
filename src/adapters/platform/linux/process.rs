use std::thread;
use std::time::{Duration, Instant};

use crate::domain::updates::OperatingSystem;

pub const OPERATING_SYSTEM: OperatingSystem = OperatingSystem::Linux;

/// Lo que se espera como mucho a que se cierre la versión anterior al actualizar.
const LONGEST_WAIT_FOR_PREVIOUS_VERSION: Duration = Duration::from_secs(15);

/// Espera a que termine el proceso `process_id` (la versión anterior, tras
/// actualizar). Si ya no existe, vuelve enseguida.
pub fn wait_for_process_to_exit(process_id: u32) {
    let started = Instant::now();
    while is_running(process_id) && started.elapsed() < LONGEST_WAIT_FOR_PREVIOUS_VERSION {
        thread::sleep(Duration::from_millis(50));
    }
}

/// Un proceso terminado que nadie ha recogido (`Z`) ya no cuenta.
fn is_running(process_id: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{process_id}/stat"))
        .is_ok_and(|stat| stat.rsplit(')').next().is_some_and(|rest| !rest.trim_start().starts_with('Z')))
}
