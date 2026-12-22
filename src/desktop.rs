// WinEvent hooks and NSWorkspace notifications are delivered on the main
// thread. A nested notification during an audio callback can be dropped.
use crate::engine::{Config, EVENTS, Engine};
use std::{
    cell::RefCell,
    env,
    ffi::{CStr, c_char},
    fs,
    path::PathBuf,
    process::ExitCode,
    time::Instant,
};

unsafe extern "C" {
    fn native_run() -> i32;
    fn native_error(message: *const c_char);
}

struct Session {
    engine: Engine,
    path: PathBuf,
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

fn with_session<T: Default>(f: impl FnOnce(&mut Session) -> T) -> T {
    SESSION.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return T::default();
        };
        state.as_mut().map(f).unwrap_or_default()
    })
}

#[unsafe(no_mangle)]
extern "C" fn sd_enabled() -> bool {
    with_session(|s| s.engine.config.general.enabled)
}

#[unsafe(no_mangle)]
extern "C" fn sd_volume() -> i32 {
    with_session(|s| (s.engine.config.general.volume * 100.).round() as i32)
}

#[unsafe(no_mangle)]
extern "C" fn sd_action(command: i32) -> bool {
    with_session(|s| {
        let engine = &mut s.engine;
        match command {
            0..=100 => engine.config.general.volume = command as f32 / 100.,
            101 => engine.config.general.enabled = !engine.config.general.enabled,
            102 => return engine.trigger(0, 0., 1., true).is_ok(),
            103 => {
                if engine.reload(&s.path).is_err() {
                    return false;
                }
            }
            _ => return false,
        }
        engine.silence().is_ok()
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sd_event(name: *const c_char) {
    // Native callers pass a static, NUL-terminated event name.
    let name = unsafe { CStr::from_ptr(name) }.to_bytes();
    if let Some(index) = EVENTS.iter().position(|e| e.name.as_bytes() == name) {
        with_session(|s| {
            let _ = s.engine.trigger(index, 0., 1., false);
        });
    }
}

#[unsafe(no_mangle)]
extern "C" fn sd_idle_ms() -> u32 {
    with_session(|s| {
        let now = Instant::now();
        s.engine.idle_deadline(now).map_or(0, |end| {
            end.saturating_duration_since(now).as_millis() as u32 + 1
        })
    })
}

#[unsafe(no_mangle)]
unsafe extern "C" fn sd_report(output: *mut u8) {
    let text = with_session(|s| s.engine.log.report(true, s.engine.audio_status()));
    // desktop.h requires a 2048-byte output buffer. Reports are ASCII only.
    let n = text.len().min(2047);
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), output, n);
        *output.add(n) = 0;
    }
}

fn run() -> Result<(), &'static CStr> {
    #[cfg(target_os = "windows")]
    let base = env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base =
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"));
    let dir = base.ok_or(c"User profile unavailable.")?.join("SonicDesk");
    fs::create_dir_all(&dir).map_err(|_| c"Cannot create the SonicDesk settings directory.")?;
    let lock =
        fs::File::create(dir.join("session.lock")).map_err(|_| c"Cannot open the session lock.")?;
    lock.try_lock()
        .map_err(|_| c"SonicDesk is already running. Open its menu to change settings.")?;
    let path = dir.join("config.toml");
    let config = Config::load(&path)
        .map_err(|_| c"Invalid SonicDesk config.toml. Correct or rename it and try again.")?;
    let mut engine = Engine::new(config).map_err(|_| c"Invalid sound assets.")?;
    engine.log.record("Native event listener started");
    SESSION.set(Some(Session { engine, path }));
    let result = unsafe { native_run() };
    SESSION.set(None);
    if result == 0 {
        Ok(())
    } else {
        Err(c"Unable to start the native desktop menu or event listener.")
    }
}

pub fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            unsafe { native_error(message.as_ptr()) };
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_handles_controls_and_reports_without_activity_details() {
        let path = env::temp_dir().join(format!("sd-test-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let config_path = path.join("config.toml");
        let engine = Engine::new(Config::load(&config_path).unwrap()).unwrap();
        SESSION.set(Some(Session {
            engine,
            path: config_path.clone(),
        }));
        assert_eq!(sd_volume(), 25);
        assert!(sd_action(50));
        assert_eq!(sd_volume(), 50);
        assert!(sd_action(101));
        assert!(!sd_enabled());
        assert!(!sd_action(102));
        unsafe { sd_event(c"window_opened".as_ptr()) }
        assert_eq!(sd_idle_ms(), 0);
        fs::write(&config_path, "[general]\nprofile='private profile'").unwrap();
        assert!(!sd_action(103));
        assert_eq!(sd_volume(), 50);
        let mut buffer = [0; 2048];
        unsafe { sd_report(buffer.as_mut_ptr()) }
        let report = CStr::from_bytes_until_nul(&buffer)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(report.contains("Configuration rejected"));
        assert!(!report.contains("private") && !report.contains("window_opened"));
        SESSION.set(None);
        fs::remove_file(config_path).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
