// Only fixed subsystem messages belong here. Never store raw OS errors,
// user config, filenames, app names or individual desktop events.
use std::{collections::VecDeque, fmt::Write, time::Instant};

const LIMIT: usize = 16;

pub struct Diagnostics {
    start: Instant,
    entries: VecDeque<(u64, &'static str)>,
}

impl Diagnostics {
    pub fn new() -> Self {
        let mut log = Self {
            start: Instant::now(),
            entries: VecDeque::new(),
        };
        log.record("Session started");
        log
    }

    pub fn record(&mut self, message: &'static str) {
        if self
            .entries
            .back()
            .is_some_and(|(_, last)| *last == message)
        {
            return;
        }
        if self.entries.len() == LIMIT {
            self.entries.pop_front();
        }
        self.entries
            .push_back((self.start.elapsed().as_secs(), message));
    }

    pub fn report(&self, source: bool, audio: &str) -> String {
        let mut report = format!(
            "SonicDesk {} / {} {}\nEvent source connected: {source}\nAudio: {audio}\nSession log (seconds since start)",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        for (seconds, message) in &self.entries {
            let _ = write!(report, "\n+{seconds}s  {message}");
        }
        report
    }
}

#[test]
fn bounded_and_deduplicated() {
    let mut log = Diagnostics::new();
    for _ in 0..100 {
        log.record("Disconnected");
        log.record("Disconnected");
        log.record("Connected");
    }
    assert_eq!(log.entries.len(), LIMIT);
    assert_eq!(
        log.report(true, "ready").matches("Disconnected").count(),
        LIMIT / 2
    );
}
