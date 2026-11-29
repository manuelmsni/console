use crate::application::ports::Clock;
use crate::domain::local_time::LocalDateTime;

/// La hora local del sistema (con su zona horaria y horario de verano).
pub struct LinuxClock;

impl Clock for LinuxClock {
    fn now(&self) -> LocalDateTime {
        // Seguro: `time` admite un puntero nulo y `localtime_r` solo rellena la estructura que le pasamos.
        let time = unsafe {
            let seconds = libc::time(std::ptr::null_mut());
            let mut time: libc::tm = std::mem::zeroed();
            libc::localtime_r(&seconds, &mut time);
            time
        };
        LocalDateTime {
            year: (time.tm_year + 1900) as u16,
            month: (time.tm_mon + 1) as u8,
            day: time.tm_mday as u8,
            hour: time.tm_hour as u8,
            minute: time.tm_min as u8,
        }
    }
}
