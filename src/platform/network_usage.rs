//! Netzwerkverkehr je Programm. Windows meldet jede Übertragung als Ereignis
//! (ETW). Mithören darf nur, wer in der Gruppe "Leistungsprotokollbenutzer"
//! ist. Die naheliegende Quelle "Kernel-Network" bleibt selbst dieser Gruppe
//! verschlossen; "TCPIP" nennt bei TCP nur die Verbindung, deshalb führt
//! [`Connections`] Buch, wem sie gehört.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, ENABLE_TRACE_PARAMETERS, ENABLE_TRACE_PARAMETERS_VERSION_2,
    EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_FILTER_DESCRIPTOR, EVENT_FILTER_TYPE_EVENT_ID, EVENT_RECORD,
    EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2,
    OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace,
    StartTraceW, TRACE_LEVEL_INFORMATION, WNODE_FLAG_TRACED_GUID,
};
use windows::core::{GUID, PCWSTR, PWSTR};

use super::{processes, wide};
use crate::model::metrics::AppTraffic;

const TCPIP: GUID = GUID::from_u128(0x2f07e2ee_15db_40f1_90ef_9d7ba282188a);
/// Sendepfad, Empfangspfad und Verbindungsaufbau.
const KEYWORDS: u64 = 0x7_0000_0000;

const TCP_ACCEPTED: u16 = 1017;
const TCP_CONNECTED: u16 = 1033;
const TCP_RECEIVED: u16 = 1074;
const UDP_SENT: u16 = 1169;
const UDP_RECEIVED: u16 = 1170;
/// Schon bestehende Verbindungen, einmal zu Beginn der Messung.
const TCP_EXISTING: u16 = 1300;
const TCP_SENT: u16 = 1332;
const EVENTS: [u16; 7] = [TCP_ACCEPTED, TCP_CONNECTED, TCP_RECEIVED, UDP_SENT, UDP_RECEIVED, TCP_EXISTING, TCP_SENT];

/// So liefert `OpenTraceW` einen Fehlschlag.
const INVALID_TRACE: u64 = u64::MAX;
const RETRY_AFTER: Duration = Duration::from_secs(60);
/// Die Ereignisse kommen bis zu drei Sekunden verspätet; der Mittelwert gleicht das aus.
const AVERAGED_SAMPLES: usize = 3;
const TOP_COUNT: usize = 3;
/// Darunter stünde nur "0.00 MB/s" da.
const MIN_BYTES_PER_SECOND: f64 = 0.005 * 1024.0 * 1024.0;

/// Eigene Namen, die sich übersetzen lassen.
pub const WINDOWS_SERVICES: &str = "Windows-Dienste";
pub const CLOSED_PROGRAM: &str = "Beendetes Programm";

/// Übertragene Bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Traffic {
    received: u64,
    sent: u64,
}

impl Traffic {
    fn add(&mut self, other: Traffic) {
        self.received += other.received;
        self.sent += other.sent;
    }
}

/// Wem welche TCP-Verbindung gehört und was je Prozess übertragen wurde.
#[derive(Default)]
struct Connections {
    /// `None` bei Verbindungen innerhalb des PCs; deren Verkehr zählt nicht.
    owners: HashMap<u64, Option<u32>>,
    /// Windows liefert die Ereignisse mehrerer Kerne leicht vertauscht. Daten
    /// können deshalb vor der Meldung ankommen, wem die Verbindung gehört.
    unassigned: HashMap<u64, Traffic>,
    totals: HashMap<u32, Traffic>,
}

impl Connections {
    /// `None`, wenn das Ereignis anders aufgebaut ist als erwartet.
    fn read(&mut self, id: u16, data: &[u8]) -> Option<()> {
        let mut fields = Fields(data);
        match id {
            TCP_ACCEPTED | TCP_CONNECTED => {
                let is_internal = fields.is_internal()?;
                let _status = fields.number()?;
                let process = fields.number()?;
                let _compartment = fields.number()?;
                self.assign(fields.pointer()?, process, is_internal);
            }
            TCP_EXISTING => {
                let connection = fields.pointer()?;
                let is_internal = fields.is_internal()?;
                let _state = fields.number()?;
                self.assign(connection, fields.number()?, is_internal);
            }
            TCP_RECEIVED => {
                let connection = fields.pointer()?;
                let received = fields.number()?.into();
                self.count_connection(connection, Traffic { received, sent: 0 });
            }
            TCP_SENT => {
                let connection = fields.pointer()?;
                let (_congestion_window, _send_window) = (fields.number()?, fields.number()?);
                let sent = fields.number()?.into();
                self.count_connection(connection, Traffic { received: 0, sent });
            }
            UDP_SENT | UDP_RECEIVED => {
                let (_endpoint, _messages) = (fields.pointer()?, fields.number()?);
                let bytes = fields.number()?.into();
                if !fields.is_internal()? {
                    let (received, sent) = if id == UDP_SENT { (0, bytes) } else { (bytes, 0) };
                    self.count(fields.number()?, Traffic { received, sent });
                }
            }
            _ => {}
        }
        Some(())
    }

    fn assign(&mut self, connection: u64, process: u32, is_internal: bool) {
        let owner = (!is_internal).then_some(process);
        self.owners.insert(connection, owner);
        let waiting = self.unassigned.remove(&connection);
        if let (Some(process), Some(traffic)) = (owner, waiting) {
            self.count(process, traffic);
        }
    }

    fn count_connection(&mut self, connection: u64, traffic: Traffic) {
        match self.owners.get(&connection) {
            Some(&Some(process)) => self.count(process, traffic),
            Some(None) => {}
            None => self.unassigned.entry(connection).or_default().add(traffic),
        }
    }

    fn count(&mut self, process: u32, traffic: Traffic) {
        self.totals.entry(process).or_default().add(traffic);
    }
}

/// Liest die Felder eines Ereignisses der Reihe nach.
struct Fields<'a>(&'a [u8]);

impl<'a> Fields<'a> {
    fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    fn pointer(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.bytes(8)?.try_into().ok()?))
    }

    /// Adresse ohne Port, wie sie in `SOCKADDR_IN` oder `SOCKADDR_IN6` steht.
    fn address(&mut self) -> Option<std::net::IpAddr> {
        const IPV6: u8 = 23;
        let length = self.number()? as usize;
        let data = self.bytes(length)?;
        Some(if data.first() == Some(&IPV6) {
            let octets: [u8; 16] = data.get(8..24)?.try_into().ok()?;
            std::net::Ipv6Addr::from(octets).to_canonical()
        } else {
            let octets: [u8; 4] = data.get(4..8)?.try_into().ok()?;
            std::net::Ipv4Addr::from(octets).into()
        })
    }

    /// Liest beide Enden: Bleibt der Verkehr im PC?
    fn is_internal(&mut self) -> Option<bool> {
        let (local, remote) = (self.address()?, self.address()?);
        Some(remote.is_loopback() || local == remote)
    }
}

/// Laufende Messung; endet mit dem Wert.
struct Trace {
    session: CONTROLTRACE_HANDLE,
    consumer: PROCESSTRACE_HANDLE,
    connections: Arc<Mutex<Connections>>,
    worker: Option<JoinHandle<()>>,
}

impl Trace {
    fn start() -> Result<Self, WIN32_ERROR> {
        let session = start_session()?;
        let connections = Arc::new(Mutex::new(Connections::default()));
        let mut name = session_name();
        // Der Rückruf bekommt einen eigenen Verweis; der Thread gibt ihn frei.
        let context = Arc::into_raw(connections.clone());
        let mut logfile = EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(name.as_mut_ptr()),
            Context: context.cast_mut().cast(),
            ..Default::default()
        };
        logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        logfile.Anonymous2.EventRecordCallback = Some(on_event);
        let consumer = unsafe { OpenTraceW(&mut logfile) };
        if consumer.Value == INVALID_TRACE {
            let error = unsafe { windows::Win32::Foundation::GetLastError() };
            drop(unsafe { Arc::from_raw(context) });
            stop_session(session);
            return Err(error);
        }
        let context = context as usize;
        let worker = std::thread::spawn(move || {
            // Kehrt erst zurück, wenn die Messung endet.
            let _ = unsafe { ProcessTrace(&[consumer], None, None) };
            drop(unsafe { Arc::from_raw(context as *const Mutex<Connections>) });
        });
        let trace = Self { session, consumer, connections, worker: Some(worker) };
        // Erst jetzt, damit die Liste der bestehenden Verbindungen ankommt.
        match enable_events(session) {
            ERROR_SUCCESS => Ok(trace),
            error => Err(error),
        }
    }

    /// Von außen beendet, etwa in der Leistungsüberwachung von Windows.
    fn has_ended(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Was seit dem letzten Aufruf je Prozess übertragen wurde.
    fn take(&self) -> HashMap<u32, Traffic> {
        self.connections.lock().map(|mut connections| std::mem::take(&mut connections.totals)).unwrap_or_default()
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        stop_session(self.session);
        let _ = unsafe { CloseTrace(self.consumer) };
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Je Programmdatei verschieden, damit sich zwei Dashboards nicht stören.
fn session_name() -> Vec<u16> {
    let program = std::env::current_exe().unwrap_or_default();
    wide(format!("Engine Room Netzwerk {}", crate::services::apps::path_hash(&program, 12)))
}

/// Windows legt den Namen der Messung direkt hinter ihren Eigenschaften ab.
#[repr(C)]
struct SessionProperties {
    properties: EVENT_TRACE_PROPERTIES,
    name: [u16; 128],
}

impl SessionProperties {
    fn new() -> Self {
        let mut properties = EVENT_TRACE_PROPERTIES {
            // Kilobyte je Puffer.
            BufferSize: 64,
            MinimumBuffers: 8,
            MaximumBuffers: 64,
            // Sekunden, nach denen auch halb volle Puffer ankommen.
            FlushTimer: 1,
            LogFileMode: EVENT_TRACE_REAL_TIME_MODE,
            LoggerNameOffset: size_of::<EVENT_TRACE_PROPERTIES>() as u32,
            ..Default::default()
        };
        properties.Wnode.BufferSize = size_of::<Self>() as u32;
        properties.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        // Zeitstempel vom Leistungszähler.
        properties.Wnode.ClientContext = 1;
        Self { properties, name: [0; 128] }
    }
}

fn start_session() -> Result<CONTROLTRACE_HANDLE, WIN32_ERROR> {
    let name = session_name();
    let start = || {
        let mut session = CONTROLTRACE_HANDLE::default();
        let mut settings = SessionProperties::new();
        let result = unsafe { StartTraceW(&mut session, PCWSTR(name.as_ptr()), (&raw mut settings).cast()) };
        if result == ERROR_SUCCESS { Ok(session) } else { Err(result) }
    };
    match start() {
        Err(ERROR_ALREADY_EXISTS) => {
            // Rest eines Dashboards, das hart beendet wurde.
            stop();
            start()
        }
        result => result,
    }
}

fn enable_events(session: CONTROLTRACE_HANDLE) -> WIN32_ERROR {
    // Aufbau von `EVENT_FILTER_EVENT_ID`: nur diese Ereignisse, Anzahl, Nummern.
    let mut filter = vec![1, EVENTS.len() as u16];
    filter.extend(EVENTS);
    let mut descriptor = EVENT_FILTER_DESCRIPTOR {
        Ptr: filter.as_ptr() as u64,
        Size: size_of_val(filter.as_slice()) as u32,
        Type: EVENT_FILTER_TYPE_EVENT_ID,
    };
    let parameters = ENABLE_TRACE_PARAMETERS {
        Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
        EnableFilterDesc: &mut descriptor,
        FilterDescCount: 1,
        ..Default::default()
    };
    let enable = EVENT_CONTROL_CODE_ENABLE_PROVIDER.0;
    let level = TRACE_LEVEL_INFORMATION as u8;
    unsafe { EnableTraceEx2(session, &TCPIP, enable, level, KEYWORDS, 0, 0, Some(&parameters)) }
}

/// Beendet die Messung dieses Programms. Windows ließe sie sonst weiterlaufen.
pub fn stop() {
    stop_session(CONTROLTRACE_HANDLE::default());
}

/// Ohne gültigen Griff zählt der Name.
fn stop_session(session: CONTROLTRACE_HANDLE) {
    let name = session_name();
    let mut settings = SessionProperties::new();
    let properties = (&raw mut settings).cast();
    let _ = unsafe { ControlTraceW(session, PCWSTR(name.as_ptr()), properties, EVENT_TRACE_CONTROL_STOP) };
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let Some(record) = (unsafe { record.as_ref() }) else {
        return;
    };
    let Some(connections) = (unsafe { record.UserContext.cast::<Mutex<Connections>>().as_ref() }) else {
        return;
    };
    if record.EventHeader.ProviderId != TCPIP || record.UserData.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(record.UserData.cast::<u8>(), record.UserDataLength.into()) };
    if let Ok(mut connections) = connections.lock() {
        let _ = connections.read(record.EventHeader.EventDescriptor.Id, data);
    }
}

/// Liefert die Programme mit dem meisten Verkehr.
#[derive(Default)]
pub struct AppTrafficSampler {
    trace: Option<Trace>,
    last_sample: Option<Instant>,
    last_attempt: Option<Instant>,
    /// Die letzten Messungen mit ihrer Dauer in Sekunden.
    recent: VecDeque<(f64, HashMap<String, Traffic>)>,
    /// Anzeigename je Programmdatei.
    names: HashMap<String, String>,
}

impl AppTrafficSampler {
    /// `None`, wenn nicht gemessen wird oder das Konto es nicht darf.
    pub fn sample(&mut self, is_wanted: bool) -> Option<Vec<AppTraffic>> {
        if !is_wanted {
            *self = Self { names: std::mem::take(&mut self.names), ..Self::default() };
            return None;
        }
        if self.trace.as_ref().is_none_or(Trace::has_ended) {
            self.trace = None;
            if self.last_attempt.is_some_and(|at| at.elapsed() < RETRY_AFTER) {
                return None;
            }
            self.last_attempt = Some(Instant::now());
            self.trace = Trace::start().ok();
            self.last_sample = Some(Instant::now());
            self.recent.clear();
        }
        let traffic = self.trace.as_ref()?.take();
        let seconds = self.last_sample.replace(Instant::now())?.elapsed().as_secs_f64();
        let mut other_names = None;
        let mut apps: HashMap<String, Traffic> = HashMap::new();
        for (process, traffic) in traffic {
            let name = self.display_name(process, &mut other_names);
            apps.entry(name).or_default().add(traffic);
        }
        self.recent.push_back((seconds, apps));
        if self.recent.len() > AVERAGED_SAMPLES {
            self.recent.pop_front();
        }
        let (mut seconds, mut apps) = (0.0, HashMap::<String, Traffic>::new());
        for (duration, sample) in &self.recent {
            seconds += duration;
            for (name, traffic) in sample {
                apps.entry(name.clone()).or_default().add(*traffic);
            }
        }
        Some(if seconds < 0.1 { Vec::new() } else { top_apps(apps, seconds) })
    }

    fn display_name(&mut self, process: u32, other_names: &mut Option<HashMap<u32, String>>) -> String {
        const SYSTEM_PROCESS: u32 = 4;
        if process == SYSTEM_PROCESS {
            return "Windows".into();
        }
        // Fremde Prozesse, etwa Dienste, nennen nur in der Prozessliste ihren Namen.
        let path = processes::path_of(process)
            .or_else(|| other_names.get_or_insert_with(processes::all_names).get(&process).cloned());
        let Some(path) = path else {
            return CLOSED_PROGRAM.into();
        };
        let name = self.names.entry(path).or_insert_with_key(|path| {
            let file = path.rsplit('\\').next().unwrap_or(path);
            if file.eq_ignore_ascii_case("svchost.exe") {
                return WINDOWS_SERVICES.into();
            }
            processes::description_of(path).unwrap_or_else(|| file.trim_end_matches(".exe").to_string())
        });
        name.clone()
    }
}

fn top_apps(apps: HashMap<String, Traffic>, seconds: f64) -> Vec<AppTraffic> {
    let mut apps: Vec<AppTraffic> = apps
        .into_iter()
        .map(|(name, traffic)| AppTraffic {
            name,
            received_per_second: traffic.received as f64 / seconds,
            sent_per_second: traffic.sent as f64 / seconds,
        })
        .filter(|app| app.total() >= MIN_BYTES_PER_SECOND)
        .collect();
    apps.sort_by(|a, b| b.total().total_cmp(&a.total()).then_with(|| a.name.cmp(&b.name)));
    apps.truncate(TOP_COUNT);
    apps
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: [u8; 4] = [192, 168, 1, 2];
    const OUTSIDE: [u8; 4] = [93, 184, 216, 34];
    const LOOPBACK: [u8; 4] = [127, 0, 0, 1];

    fn address(octets: [u8; 4]) -> Vec<u8> {
        let mut data = 16u32.to_le_bytes().to_vec();
        data.extend([2, 0, 1, 187]);
        data.extend(octets);
        data.extend([0; 8]);
        data
    }

    fn numbers(values: &[u32]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    fn pointer(value: u64) -> Vec<u8> {
        value.to_le_bytes().to_vec()
    }

    #[test]
    fn tcp_is_counted_for_the_owner_of_the_connection() {
        let mut connections = Connections::default();
        let existing = [pointer(7), address(HOME), address(OUTSIDE), numbers(&[4, 42])].concat();
        let connected = [address(HOME), address(OUTSIDE), numbers(&[0, 43, 1]), pointer(8)].concat();
        let internal = [address(LOOPBACK), address(LOOPBACK), numbers(&[0, 44, 1]), pointer(9)].concat();
        // Diese Daten kommen vor der Meldung über die Verbindung an.
        connections.read(TCP_RECEIVED, &[pointer(7), numbers(&[20, 1])].concat()).unwrap();
        connections.read(TCP_RECEIVED, &[pointer(9), numbers(&[20, 1])].concat()).unwrap();
        connections.read(TCP_EXISTING, &existing).unwrap();
        connections.read(TCP_CONNECTED, &connected).unwrap();
        connections.read(TCP_ACCEPTED, &internal).unwrap();
        for connection in [7, 8, 9, 10] {
            connections.read(TCP_RECEIVED, &[pointer(connection), numbers(&[1500, 1])].concat()).unwrap();
            connections.read(TCP_SENT, &[pointer(connection), numbers(&[1, 2, 100, 5])].concat()).unwrap();
        }
        let expected = Traffic { received: 1500, sent: 100 };
        assert_eq!(connections.totals, HashMap::from([(42, Traffic { received: 1520, sent: 100 }), (43, expected)]));
        assert!(connections.read(TCP_EXISTING, &existing[..30]).is_none(), "abgeschnittenes Ereignis");
    }

    #[test]
    fn udp_names_the_process_itself() {
        let event = |remote| [pointer(1), numbers(&[2, 2600]), address(HOME), address(remote), numbers(&[42])].concat();
        let mut connections = Connections::default();
        connections.read(UDP_RECEIVED, &event(OUTSIDE)).unwrap();
        connections.read(UDP_SENT, &event(LOOPBACK)).unwrap();
        connections.read(UDP_SENT, &event(HOME)).unwrap();
        assert_eq!(connections.totals, HashMap::from([(42, Traffic { received: 2600, sent: 0 })]));
    }

    /// Braucht Netz und die Gruppe "Leistungsprotokollbenutzer":
    /// `cargo test -- --ignored real_download`
    #[test]
    #[ignore]
    fn real_download_is_counted_completely() {
        const BYTES: u64 = 20_000_000;
        let trace = Trace::start().expect("keine Rechte");
        let mut download = std::process::Command::new("curl")
            .args(["-s", "-o", "NUL", &format!("https://speed.cloudflare.com/__down?bytes={BYTES}")])
            .spawn()
            .unwrap();
        let process = download.id();
        download.wait().unwrap();
        // Die letzten Ereignisse kommen bis zu drei Sekunden später.
        std::thread::sleep(Duration::from_secs(4));
        let received = trace.take()[&process].received;
        // Dazu kommen Verschlüsselung und Antwortköpfe.
        assert!((BYTES..BYTES * 11 / 10).contains(&received), "{received} von {BYTES} Bytes");
    }

    #[test]
    fn only_the_busiest_apps_remain() {
        let traffic = |megabytes: u64| Traffic { received: megabytes << 20, sent: 0 };
        let apps = [("a", 1), ("b", 9), ("c", 0), ("d", 5), ("e", 7)];
        let apps = apps.map(|(name, megabytes)| (name.to_string(), traffic(megabytes)));
        let top = top_apps(HashMap::from(apps.clone()), 2.0);
        assert_eq!(top.iter().map(|app| app.name.as_str()).collect::<Vec<_>>(), ["b", "e", "d"]);
        assert_eq!(top[0].received_per_second, 4.5 * 1024.0 * 1024.0);
        assert!(top_apps(HashMap::from([apps[2].clone()]), 1.0).is_empty());
    }
}
