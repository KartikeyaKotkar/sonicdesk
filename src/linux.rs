use crate::audio::Mixer;
use crate::engine::{Adapter, Config, EVENTS, Engine};
use std::{
    env, fs,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{
            fs::{FileTypeExt, MetadataExt},
            net::{UnixDatagram, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant},
};

const HELP: &str = "sonicdesk start | stop | status | toggle | mute | reload | volume 0..100 | profile mechanical | test EVENT | gui | doctor | report";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn config_path() -> Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => PathBuf::from(env::var_os("HOME").ok_or("missing HOME")?).join(".config"),
    };
    Ok(base.join("sonicdesk/config.toml"))
}

fn hyprland(runtime: &Path) -> io::Result<UnixStream> {
    let root = runtime.join("hypr");
    let signature = env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default();
    if !signature.is_empty() && !signature.contains('/') {
        match UnixStream::connect(root.join(&signature).join(".socket2.sock")) {
            Ok(stream) => return Ok(stream),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) => {}
            Err(e) => return Err(e),
        }
    }
    // Crashed instances can leave stale sockets alongside a new compositor.
    let mut live = None;
    for entry in fs::read_dir(root)? {
        let path = entry?.path().join(".socket2.sock");
        match UnixStream::connect(path) {
            Ok(stream) if live.is_none() => live = Some(stream),
            Ok(_) => return Err(io::Error::other("ambiguous Hyprland session")),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) => {}
            Err(e) => return Err(e),
        }
    }
    live.ok_or_else(|| io::Error::other("no live Hyprland socket"))
}

struct SocketFile(PathBuf);
impl Drop for SocketFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn request(runtime: &Path, cmd: &str) -> Result<String> {
    let path = runtime.join(format!("sonicdesk-{}.sock", std::process::id()));
    let client = UnixDatagram::bind(&path)?;
    let _cleanup = SocketFile(path);
    client.set_read_timeout(Some(Duration::from_secs(2)))?;
    client.set_write_timeout(Some(Duration::from_secs(2)))?;
    client
        .connect(runtime.join("sonicdesk.sock"))
        .map_err(|e| format!("daemon unavailable: {e}"))?;
    client.send(cmd.as_bytes())?;
    let mut buf = [0; 4096];
    let n = client.recv(&mut buf)?;
    let reply = std::str::from_utf8(&buf[..n])?;
    if let Some(e) = reply.strip_prefix("error: ") {
        return Err(e.into());
    }
    Ok(reply.to_owned())
}

fn command(engine: &mut Engine, cmd: &str, connected: bool) -> Result<String> {
    match cmd.split_ascii_whitespace().collect::<Vec<_>>().as_slice() {
        ["report"] => return Ok(engine.log.report(connected, engine.audio_status())),
        ["status"] => {
            return Ok(format!(
                "enabled={} volume={:.0}% profile=mechanical hyprland={} audio={}",
                engine.config.general.enabled,
                engine.config.general.volume * 100.,
                connected,
                engine.audio_status()
            ));
        }
        ["mute"] => engine.config.general.enabled = false,
        ["toggle"] => engine.config.general.enabled = !engine.config.general.enabled,
        ["volume", num] => {
            let value = num.parse::<u8>().map_err(|_| "expected volume 0..100")?;
            if value > 100 {
                return Err("expected volume 0..100".into());
            }
            engine.config.general.volume = value as f32 / 100.;
        }
        ["reload"] => engine.reload(&config_path()?)?,
        ["profile", "mechanical"] => return Ok("mechanical".into()),
        ["test", name] => {
            let i = EVENTS
                .iter()
                .position(|e| e.name == *name)
                .ok_or("unknown event")?;
            engine.trigger(i, 0., 1., true)?;
            return Ok("queued".into());
        }
        ["stop"] => return Ok("stopping".into()),
        _ => return Err(HELP.into()),
    }
    engine.silence()?;
    Ok(format!(
        "enabled={} volume={:.0}%",
        engine.config.general.enabled,
        engine.config.general.volume * 100.
    ))
}

// Block before SDL starts threads, so termination is handled in the poll loop.
fn shutdown_fd() -> io::Result<OwnedFd> {
    unsafe {
        let mut mask = std::mem::zeroed();
        libc::sigemptyset(&mut mask);
        libc::sigaddset(&mut mask, libc::SIGINT);
        libc::sigaddset(&mut mask, libc::SIGTERM);
        if libc::sigprocmask(libc::SIG_BLOCK, &mask, std::ptr::null_mut()) < 0 {
            return Err(io::Error::last_os_error());
        }
        let fd = libc::signalfd(-1, &mask, libc::SFD_CLOEXEC);
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(OwnedFd::from_raw_fd(fd))
    }
}

#[derive(Default)]
struct Input {
    adapter: Adapter,
    line: Vec<u8>,
}
impl Input {
    fn feed(&mut self, bytes: &[u8], engine: &mut Engine) {
        for &b in bytes {
            if b == b'\n' {
                if let Some((i, pan, pitch)) = self.adapter.parse(&self.line) {
                    let _ = engine.trigger(i, pan, pitch, false);
                }
                self.line.clear();
            } else if self.line.len() < 128 && !self.line.ends_with(b",") {
                // No second field needed. Discard window classes and titles.
                self.line.push(b);
            }
        }
    }
}

fn daemon(runtime: &Path) -> Result<()> {
    let lock = fs::File::create(runtime.join("sonicdesk.lock"))?;
    lock.try_lock().map_err(|_| "daemon already running")?;
    let signal = shutdown_fd()?;
    let engine = Engine::new(Config::load(&config_path()?)?)?;
    let path = runtime.join("sonicdesk.sock");
    if path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
    {
        fs::remove_file(&path)?;
    }
    let control = UnixDatagram::bind(&path)?;
    let _cleanup = SocketFile(path);
    serve(engine, control, signal, || hyprland(runtime))
}

fn serve<S: Read + AsRawFd>(
    mut engine: Engine,
    control: UnixDatagram,
    signal: OwnedFd,
    mut connect: impl FnMut() -> io::Result<S>,
) -> Result<()> {
    control.set_nonblocking(true)?;
    let mut compositor = None;
    let mut input = Input::default();
    let mut retry = Instant::now();
    loop {
        if compositor.is_none() && Instant::now() >= retry {
            compositor = connect().ok();
            engine.log.record(if compositor.is_some() {
                "Hyprland connected"
            } else {
                "Hyprland unavailable"
            });
            retry = Instant::now() + Duration::from_secs(2);
        }
        let reconnect = compositor.is_none().then_some(retry);
        let idle = engine.idle_deadline(Instant::now());
        let timeout = reconnect
            .into_iter()
            .chain(idle)
            .min()
            .map_or(-1, |deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as i32
                    + 1
            });
        let mut fds = [
            signal.as_raw_fd(),
            control.as_raw_fd(),
            compositor.as_ref().map_or(-1, AsRawFd::as_raw_fd),
        ]
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // All descriptors stay owned for this call.
        if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) } < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(err.into());
        }
        if fds[0].revents != 0 {
            break;
        }
        if fds[1].revents != 0 {
            let mut buf = [0; 256];
            let (n, peer) = control.recv_from(&mut buf)?;
            let cmd = std::str::from_utf8(&buf[..n]).unwrap_or("");
            let reply = command(&mut engine, cmd, compositor.is_some())
                .unwrap_or_else(|e| format!("error: {e}"));
            // Paired sockets have no filesystem address.
            if let Some(path) = peer.as_pathname() {
                let _ = control.send_to(reply.as_bytes(), path);
            } else {
                let _ = control.send(reply.as_bytes());
            }
            if reply == "stopping" {
                break;
            }
        }
        if fds[2].revents != 0
            && let Some(stream) = &mut compositor
        {
            let mut buf = [0; 8192];
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => {
                    engine.log.record("Hyprland disconnected");
                    compositor = None;
                    input = Input::default();
                }
                Ok(n) => input.feed(&buf[..n], &mut engine),
            }
        }
    }
    Ok(())
}

fn run() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let cmd = args.join(" ");
    if matches!(cmd.as_str(), "" | "--help" | "-h" | "help") {
        println!("{HELP}");
        for e in &EVENTS {
            println!("  {}", e.name)
        }
        return Ok(());
    }
    if cmd == "gui" {
        use std::os::unix::process::CommandExt;
        let path = env::current_exe()?.with_file_name("sonicdesk-settings");
        let error = std::process::Command::new(path).exec();
        return Err(format!("install sonicdesk-settings beside sonicdesk: {error}").into());
    }
    let runtime = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").ok_or("missing XDG_RUNTIME_DIR")?);
    let meta = runtime.symlink_metadata()?;
    if !runtime.is_absolute()
        || !meta.is_dir()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
    {
        return Err("expected a private XDG_RUNTIME_DIR owned by current user".into());
    }
    match cmd.as_str() {
        "start" => daemon(&runtime)?,
        "report" => match request(&runtime, "report") {
            Ok(report) => println!("{report}"),
            Err(_) => {
                let valid = config_path().is_ok_and(|p| Config::load(&p).is_ok());
                println!(
                    "SonicDesk {} / {} {}\nDaemon unavailable\nConfiguration valid: {valid}",
                    env!("CARGO_PKG_VERSION"),
                    env::consts::OS,
                    env::consts::ARCH
                );
            }
        },
        "doctor" => {
            let path = config_path()?;
            let config = Engine::new(Config::load(&path)?)?;
            let source = if path.exists() { "loaded" } else { "defaults" };
            println!(
                "config: {} ({source}), {} samples OK",
                path.display(),
                EVENTS.len()
            );
            drop(config);
            println!(
                "daemon: {}",
                request(&runtime, "status").unwrap_or_else(|e| e.to_string())
            );
            let ipc = hyprland(&runtime);
            let audio = Mixer::open();
            if let Err(e) = &ipc {
                eprintln!("Hyprland: {e}")
            }
            if let Err(e) = &audio {
                eprintln!("audio: {e}")
            }
            if ipc.is_err() || audio.is_err() {
                return Err("device checks failed".into());
            }
            println!("Hyprland and audio available");
        }
        _ => println!("{}", request(&runtime, &cmd)?),
    }
    Ok(())
}

pub fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sonicdesk: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn playback_and_controls() {
        // Isolate SDL and XDG settings from the developer's desktop.
        if env::var_os("SONICDESK_TEST_CHILD").is_none() {
            let dir = env::temp_dir().join(format!("sonicdesk-test-{}", std::process::id()));
            fs::create_dir(&dir).unwrap();
            let status = Command::new(env::current_exe().unwrap())
                .args(["--exact", "linux::tests::playback_and_controls"])
                .env("SONICDESK_TEST_CHILD", "1")
                .env("SDL_AUDIO_DRIVER", "dummy")
                .env("XDG_CONFIG_HOME", &dir)
                .status()
                .unwrap();
            fs::remove_dir_all(dir).unwrap();
            assert!(status.success());
            return;
        }
        let path = config_path().unwrap();
        fs::create_dir(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "[audio]\nmax_voices=1\n[events.window_opened]\ncooldown_ms=5000",
        )
        .unwrap();
        let mut engine = Engine::new(Config::load(&path).unwrap()).unwrap();
        let mut input = Input::default();
        assert_eq!(engine.audio_status(), "standby");
        input.feed(b"activewindowv2>>a\nopenwin", &mut engine);
        input.feed(b"dow>>a,1,class,private title", &mut engine);
        assert_eq!(input.line, b"openwindow>>a,");
        input.feed(b"\n", &mut engine);
        assert_eq!(engine.audio_status(), "ready");
        let mut run = |cmd: &str| command(&mut engine, cmd, true);
        assert_eq!(
            run("test window_opened").unwrap_err().to_string(),
            "cooldown"
        );
        assert_eq!(
            run("test window_closed").unwrap_err().to_string(),
            "voice limit"
        );
        run("mute").unwrap();
        assert!(run("test window_closed").is_err());
        run("toggle").unwrap();
        run("test window_focused").unwrap();
        run("volume 73").unwrap();
        assert!(run("volume 101").is_err());
        for bad in [
            "[audio]\nmax_voices=0",
            "[general]\nvolume=nan",
            "[events.bad]",
            "broken",
        ] {
            fs::write(&path, bad).unwrap();
            assert!(run("reload").is_err());
            assert!(run("status").unwrap().contains("73%"));
        }
        fs::write(&path, "[general]\nvolume=0.2").unwrap();
        assert!(run("reload").unwrap().contains("20%"));
        for event in EVENTS {
            run("volume 20").unwrap();
            run(&format!("test {}", event.name)).unwrap();
        }

        fs::write(&path, "[events.window_opened]\ncooldown_ms=5000").unwrap();
        run("reload").unwrap();
        assert!(
            engine
                .idle_deadline(Instant::now() + Duration::from_secs(31))
                .is_none()
        );
        assert_eq!(engine.audio_status(), "standby");
        let (client, control) = UnixDatagram::pair().unwrap();
        let (first, mut mock) = io::pipe().unwrap();
        let (next, mut replacement) = io::pipe().unwrap();
        let (signal, sender) = io::pipe().unwrap();
        let mut sources = [first, next].into_iter();
        let driver = std::thread::spawn(move || {
            use std::io::Write;
            let _sender = sender;
            let request = |cmd: &str| {
                client.send(cmd.as_bytes()).unwrap();
                let mut fd = libc::pollfd {
                    fd: client.as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                };
                assert_eq!(unsafe { libc::poll(&mut fd, 1, 5000) }, 1);
                let mut buf = [0; 256];
                let n = client.recv(&mut buf).unwrap();
                String::from_utf8(buf[..n].to_vec()).unwrap()
            };
            assert!(request("status").contains("hyprland=true"));
            mock.write_all(b"workspacev2>>3,x\nopenwin").unwrap();
            drop(mock);
            replacement
                .write_all(b"openwindow>>abc,1,app,title\n")
                .unwrap();
            // Wait until the daemon has consumed the replacement stream.
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let status = request("status");
                if status.contains("hyprland=false") {
                    break;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            while request("status").contains("hyprland=false") {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(request("test window_opened"), "error: cooldown");
            assert_eq!(request("stop"), "stopping");
        });
        serve(engine, control, signal.into(), || {
            Ok(sources.next().unwrap())
        })
        .unwrap();
        driver.join().unwrap();
    }
}
