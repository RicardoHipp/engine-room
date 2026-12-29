//! Limits des Claude-Abos. Claude Code gibt sie mit `/usage` selbst aus; die
//! Anmeldung bleibt dabei allein bei Claude Code, und die Abfrage verbraucht nichts.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

pub const REFRESH: Duration = Duration::from_secs(5 * 60);

/// Ein Zeitfenster, für das ein Limit gilt.
#[derive(Clone, Debug, PartialEq)]
pub enum Period {
    FiveHours,
    Week,
    /// Eigenes Wochenlimit eines Modells.
    ModelWeek(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    pub period: Period,
    pub used_percent: f32,
    /// Fehlt, solange das Zeitfenster noch nicht angefangen hat.
    pub reset: Option<Reset>,
}

/// Ortszeit, ab der das Limit wieder frei ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reset {
    /// Monat und Tag; fehlt, wenn es heute ist.
    pub date: Option<(u16, u16)>,
    /// Steht nur dabei, wenn es nicht das laufende ist.
    pub year: Option<u16>,
    pub hour: u16,
    pub minute: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClaudeError {
    NotInstalled,
    /// Claude Code nennt keine Limits, meist weil niemand mit einem Abo angemeldet ist.
    NoLimits,
    /// Statt der Limits kam eine Antwort von Claude. Das kostet und darf sich
    /// nicht wiederholen.
    Unsupported,
    Failed,
}

impl ClaudeError {
    pub fn message(self) -> &'static str {
        match self {
            Self::NotInstalled => {
                "Claude Code wurde nicht gefunden. Installiere es und melde dich dort einmal mit deinem Abo an."
            }
            Self::NoLimits => {
                "Claude Code nennt keine Limits. Starte „claude“ im Terminal und melde dich mit deinem Abo an."
            }
            Self::Unsupported => "Diese Version von Claude Code kann die Limits nicht ausgeben.",
            Self::Failed => "Claude Code hat nicht geantwortet. Aktualisiere es, falls das so bleibt.",
        }
    }
}

/// Sucht Claude Code dort, wo sein Installationsprogramm es ablegt, und im Suchpfad.
pub fn program() -> Option<PathBuf> {
    let own = std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(r".local\bin"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folders: Vec<PathBuf> = own.into_iter().chain(std::env::split_paths(&path)).collect();
    // Mit npm installiert ist es eine Befehlsdatei.
    ["claude.exe", "claude.cmd"]
        .iter()
        .flat_map(|name| folders.iter().map(move |folder| folder.join(name)))
        .find(|file| file.is_absolute() && file.is_file())
}

pub fn fetch() -> Result<Vec<Limit>, ClaudeError> {
    let program = program().ok_or(ClaudeError::NotInstalled)?;
    parse_answer(&run(program).ok_or(ClaudeError::Failed)?)
}

fn run(program: PathBuf) -> Option<Vec<u8>> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const TIMEOUT: Duration = Duration::from_secs(60);
    let mut command = Command::new(program);
    command
        // Ohne Erweiterungen geht es schneller, und es laufen keine fremden Skripte mit.
        .args(["--safe-mode", "--no-session-persistence", "--output-format", "json", "-p", "/usage"])
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    // Aus einer laufenden Claude-Sitzung gestartet, gälte sonst deren Umgebung.
    if std::env::var_os("CLAUDECODE").is_some() {
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.starts_with("CLAUDE") || text.starts_with("ANTHROPIC") {
                command.env_remove(&name);
            }
        }
    }
    let mut child = command.spawn().ok()?;
    let mut output = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        output.read_to_end(&mut bytes).map(|_| bytes)
    });
    let started = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    reader.join().ok()?.ok()
}

fn parse_answer(bytes: &[u8]) -> Result<Vec<Limit>, ClaudeError> {
    let answer: Value = serde_json::from_slice(bytes).map_err(|_| ClaudeError::Failed)?;
    if answer["num_turns"].as_u64().is_some_and(|turns| turns > 0) {
        return Err(ClaudeError::Unsupported);
    }
    let limits: Vec<Limit> = answer["result"].as_str().unwrap_or_default().lines().filter_map(parse_line).collect();
    if limits.is_empty() { Err(ClaudeError::NoLimits) } else { Ok(limits) }
}

/// Liest zum Beispiel
/// `Current week (all models): 28% used · day 3 of 7 · resets Jan 3, 2027, 2am (Europe/Berlin)`.
fn parse_line(line: &str) -> Option<Limit> {
    let (name, values) = line.trim().split_once(": ")?;
    let period = match name {
        "Current session" => Period::FiveHours,
        "Current week" | "Current week (all models)" => Period::Week,
        _ => Period::ModelWeek(name.strip_prefix("Current week (")?.strip_suffix(')')?.to_string()),
    };
    let (used, _) = values.split_once("% used")?;
    let reset = values.split_once("resets ").and_then(|(_, reset)| parse_reset(reset));
    Some(Limit { period, used_percent: used.parse().ok()?, reset })
}

/// `Dec 29, 12:50pm`, `Jan 3, 2027, 2am` oder nur `2am`, dahinter die Zeitzone.
fn parse_reset(text: &str) -> Option<Reset> {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let text = text.split(" (").next()?.trim();
    let mut parts: Vec<&str> = text.split(", ").collect();
    let time = parts.pop()?;
    let is_afternoon = time.ends_with("pm");
    let clock = time.strip_suffix("pm").or(time.strip_suffix("am"))?;
    let (hour, minute) = clock.split_once(':').unwrap_or((clock, "0"));
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    let date = match parts.first() {
        Some(date) => {
            let (month, day) = date.split_once(' ')?;
            let month = MONTHS.iter().position(|name| month.starts_with(name))?;
            Some((month as u16 + 1, day.parse().ok()?))
        }
        None => None,
    };
    let year = parts.get(1).and_then(|year| year.parse().ok());
    Some(Reset { date, year, hour: hour % 12 + if is_afternoon { 12 } else { 0 }, minute })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(turns: u32, result: &str) -> Vec<u8> {
        serde_json::json!({ "num_turns": turns, "result": result }).to_string().into_bytes()
    }

    #[test]
    fn reads_the_limits() {
        let text = "You are currently using your subscription to power your Claude Code usage\n\n\
            Current session: 12% used · 52m of 5h · resets Dec 29, 12:50pm (Europe/Berlin)\n\
            Current week (all models): 28% used · day 3 of 7 · resets Jan 3, 2027, 2am (Europe/Berlin)\n\
            Current week (Fable): 0% used\n\n\
            Last 24h · 823 requests\n  86%  Start fresh when you switch tasks: 12% used";
        let limits = parse_answer(&answer(0, text)).unwrap();
        assert_eq!(limits.len(), 3);
        assert_eq!((&limits[0].period, limits[0].used_percent), (&Period::FiveHours, 12.0));
        assert_eq!(limits[0].reset, Some(Reset { date: Some((12, 29)), year: None, hour: 12, minute: 50 }));
        assert_eq!((&limits[1].period, limits[1].used_percent), (&Period::Week, 28.0));
        assert_eq!(limits[1].reset, Some(Reset { date: Some((1, 3)), year: Some(2027), hour: 2, minute: 0 }));
        assert_eq!(limits[2].period, Period::ModelWeek("Fable".into()));
        assert_eq!(limits[2].reset, None);
    }

    #[test]
    fn reads_every_kind_of_time() {
        let time = |text| parse_reset(text).map(|reset| (reset.date, reset.hour, reset.minute));
        assert_eq!(time("12am (Europe/Berlin)"), Some((None, 0, 0)));
        assert_eq!(time("Oct 13, 7am"), Some((Some((10, 13)), 7, 0)));
        assert_eq!(time("Oct 13, 11:05pm (UTC)"), Some((Some((10, 13)), 23, 5)));
        assert_eq!(time("bald"), None);
    }

    #[test]
    fn recognizes_answers_without_limits() {
        assert_eq!(parse_answer(b"error: unknown option"), Err(ClaudeError::Failed));
        assert_eq!(parse_answer(&answer(0, "Please run /login")), Err(ClaudeError::NoLimits));
        assert_eq!(parse_answer(&answer(1, "Current session: 12% used")), Err(ClaudeError::Unsupported));
    }

    /// Fragt das installierte Claude Code; braucht eine Anmeldung.
    #[test]
    #[ignore]
    fn asks_the_real_program() {
        let limits = fetch().unwrap();
        println!("{limits:?}");
        assert!(limits.iter().any(|limit| limit.period == Period::Week));
    }
}
