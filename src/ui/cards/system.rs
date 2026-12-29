//! Kacheln mit Messwerten.

use egui::{Align, Layout, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::app::{Dialog, HistoryKind};
use crate::model::format;
use crate::model::metrics::{Gpu, LinkKind};
use crate::model::texts::Language;
use crate::platform::program_names::{CLOSED_PROGRAM, WINDOWS_SERVICES};
use crate::ui::Scene;
use crate::ui::glide::glide;
use crate::ui::theme::{Theme, mix};
use crate::ui::widgets::{
    card_heading, empty_state, inside, link_button, meter, muted, one_line, paint_meter, separator, split_row, status,
    strong, text,
};

const MIN_CORES_HEIGHT: f32 = 30.0;

/// "97% ↗ Verlauf" in der Kopfzeile; ein Klick öffnet das Diagramm.
fn history_heading(ui: &mut Ui, scene: &mut Scene, title: &str, load: Option<f32>, kind: HistoryKind) {
    let (theme, language) = (scene.theme, scene.text);
    let mut open = false;
    card_heading(ui, theme, title, |ui| {
        open = link_button(ui, theme, &format!("↗ {}", language.t("Verlauf"))).clicked();
        strong(ui, theme, 12.5, &load.map_or("--%".into(), |load| format!("{load:.0}%")));
    });
    if open {
        scene.app.open(Dialog::History(kind));
    }
}

/// Balken unter der Überschrift. Alle Messwerte kommen gleichzeitig, deshalb
/// teilen sich gleitende Balken dieselben Zwischenbilder.
fn load_meter(ui: &mut Ui, scene: &Scene, name: &str, percent: f32) {
    let glides = scene.app.data.measured && scene.app.glides_bars();
    let shown = if glides { glide(ui, name, &[percent])[0] } else { percent };
    meter(ui, scene.theme, shown / 100.0);
}

/// In der breiten Kachel stehen neben den Kernen die Programme mit der höchsten Last.
pub fn cpu(ui: &mut Ui, scene: &mut Scene, is_wide: bool) {
    let measured = scene.app.data.measured;
    let mut cpu = scene.app.data.snapshot.cpu.clone();
    let mut title = scene.text.t("CPU").to_string();
    if let Some(degrees) = cpu.temperature.filter(|_| scene.app.preferences.is_element_visible("cpu-temperature")) {
        title += &format!(" · {degrees:.0} °C");
    }
    history_heading(ui, scene, &title, measured.then_some(cpu.load), HistoryKind::Cpu);
    let theme = scene.theme;
    if measured && scene.app.glides_bars() {
        cpu.per_core = glide(ui, "cpu-kerne", &cpu.per_core);
    }
    let shows = |element| scene.app.preferences.is_element_visible(element);
    if shows("cpu-meter") {
        load_meter(ui, scene, "cpu-last", cpu.load);
    }
    if shows("cpu-name") {
        ui.add_space(3.0);
        let name = if measured {
            // Wie die Vorlage ohne den Hersteller davor.
            let model = cpu.name.trim_start_matches("AMD ").trim_start_matches("Intel(R) ");
            scene.text.f("{} · {} Kerne", &[&model, &cpu.logical_cores])
        } else {
            scene.text.t("Prozessor wird geladen").into()
        };
        one_line(ui, theme.regular(12.5), theme.muted, &name);
    }
    let shows_cores = shows("cpu-cores") && !cpu.per_core.is_empty();
    let shows_apps = is_wide && shows("cpu-apps");
    if shows_cores || shows_apps {
        ui.add_space(4.0);
    }
    let height = (ui.min_rect().bottom() - ui.cursor().top()).max(MIN_CORES_HEIGHT);
    match (shows_cores, shows_apps) {
        (true, true) => {
            let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
            let (left, right) = area.split_left_right_at_fraction(0.5);
            inside(ui, left.with_max_x(left.right() - 8.0), Layout::top_down(Align::Min), |ui| {
                core_grid(ui, theme, &cpu.per_core, height);
            });
            inside(ui, right.with_min_x(right.left() + 8.0), Layout::top_down(Align::Min), |ui| {
                app_loads(ui, scene, height);
            });
        }
        (false, true) => app_loads(ui, scene, height),
        (true, false) => core_grid(ui, theme, &cpu.per_core, height),
        (false, false) => {}
    }
}

/// So viele Programme, wie in `height` passen.
fn app_loads(ui: &mut Ui, scene: &Scene, height: f32) {
    const ROW: f32 = 20.0;
    let (theme, language) = (scene.theme, scene.text);
    let Some(apps) = &scene.app.data.snapshot.top_load else {
        muted(ui, theme, 12.5, language.t("Apps werden gemessen …"));
        return;
    };
    if apps.is_empty() {
        muted(ui, theme, 12.5, language.t("Zurzeit kaum Last"));
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    let row = theme.line(12.5).max(ROW);
    let count = (height / row).floor().max(1.0) as usize;
    for app in apps.iter().take(count) {
        split_row(
            ui,
            ROW,
            |ui| drop(one_line(ui, theme.regular(12.5), theme.text, program_name(language, &app.name))),
            |ui| drop(muted(ui, theme, 12.5, &format!("{:.1}%", app.percent))),
        );
    }
}

/// Namen von Programmen bleiben, wie sie sind; nur eigene werden übersetzt.
fn program_name(language: Language, name: &str) -> &str {
    match name {
        own @ (WINDOWS_SERVICES | CLOSED_PROGRAM) => language.t(own),
        name => name,
    }
}

/// Ein Balken je logischem Kern; zusammen füllen sie die ganze Höhe.
fn core_grid(ui: &mut Ui, theme: &Theme, loads: &[f32], height: f32) {
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let gap = match loads.len() {
        0..=32 => 3.0,
        33..=128 => 2.0,
        _ => 1.0,
    };
    let columns = core_columns(loads.len(), area.size(), gap);
    let rows = loads.len().div_ceil(columns);
    let pitch = (area.size() + vec2(gap, gap)) / vec2(columns as f32, rows as f32);
    // Auf ganze Pixel gelegt, sonst wirken schmale Balken ungleich breit.
    let corner = |column: usize, row: usize| (area.min + vec2(column as f32, row as f32) * pitch).round();
    let radius = (pitch.min_elem() / 5.0).clamp(0.0, 3.0);
    let empty = if theme.light { theme.track } else { mix(egui::Color32::BLACK, theme.card_end, 0.42) };
    let fill = mix(theme.glow, theme.accent, 0.55);
    for (index, load) in loads.iter().enumerate() {
        let (column, row) = (index % columns, index / columns);
        let cell = Rect::from_min_max(corner(column, row), corner(column + 1, row + 1) - vec2(gap, gap));
        ui.painter().rect_filled(cell, radius, empty);
        let level = (cell.height() * (load / 100.0).min(1.0)).max(1.0);
        ui.painter().rect_filled(Rect::from_min_max(pos2(cell.left(), cell.bottom() - level), cell.max), radius, fill);
    }
}

/// Wählt die Spaltenzahl so, dass die Balken möglichst groß werden und die
/// letzte Reihe möglichst voll ist.
fn core_columns(count: usize, area: Vec2, gap: f32) -> usize {
    /// Balken dürfen höher als breit sein, dann ist die Last besser abzulesen.
    const HEIGHT_TO_WIDTH: f32 = 1.5;
    let score = |columns: usize| {
        let rows = count.div_ceil(columns);
        let width = (area.x + gap) / columns as f32 - gap;
        let height = (area.y + gap) / rows as f32 - gap;
        let filled = count as f32 / (columns * rows) as f32;
        (width * HEIGHT_TO_WIDTH).min(height) * filled
    };
    (1..=count).max_by(|&a, &b| score(a).total_cmp(&score(b))).unwrap_or(1)
}

pub fn memory(ui: &mut Ui, scene: &mut Scene) {
    let memory = scene.app.data.snapshot.memory;
    let load = scene.app.data.measured.then(|| memory.used_percent());
    history_heading(ui, scene, scene.text.t("Arbeitsspeicher"), load, HistoryKind::Memory);
    let theme = scene.theme;
    let shows = |element| scene.app.preferences.is_element_visible(element);
    if shows("memory-meter") {
        load_meter(ui, scene, "speicher-last", memory.used_percent());
    }
    if shows("memory-detail") {
        ui.add_space(3.0);
        let detail = scene.text.f("{} von {}", &[&format::bytes(memory.used()), &format::bytes(memory.total)]);
        muted(ui, theme, 12.5, &detail);
    }
    if shows("memory-free") {
        ui.add_space(18.0);
        split_row(
            ui,
            22.0,
            |ui| drop(text(ui, theme, 12.5, scene.text.t("Verfügbar"))),
            |ui| drop(strong(ui, theme, 13.0, &format::bytes(memory.available))),
        );
    }
}

pub fn network(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let snapshot = &scene.app.data.snapshot;
    let state = match snapshot.network.as_ref().map(|network| network.kind) {
        None if !scene.app.data.measured => "--",
        None => language.t("Getrennt"),
        Some(LinkKind::Lan) => language.t("Verbunden über LAN"),
        Some(LinkKind::Wlan) => language.t("Verbunden über WLAN"),
        Some(LinkKind::Other) => language.t("Verbunden"),
    };
    card_heading(ui, theme, language.t("Netzwerk"), |ui| status(ui, theme, state));
    if scene.app.preferences.is_element_visible("network-rates") {
        let rate = |value: Option<f64>| value.map_or("-- MB/s".into(), format::rate);
        let received = rate(snapshot.network.as_ref().and_then(|network| network.received_per_second));
        let sent = rate(snapshot.network.as_ref().and_then(|network| network.sent_per_second));
        let rates_height = (theme.line(11.0) + theme.line(15.5) + 1.0).max(44.0);
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), rates_height), Sense::hover());
        let (left, right) = area.split_left_right_at_fraction(0.5);
        for (side, label, value) in [
            (left, format!("↓ {}", language.t("Empfang")), received),
            (right.with_min_x(right.left() + 10.0), format!("↑ {}", language.t("Versand")), sent),
        ] {
            inside(ui, side, Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                text(ui, theme, 11.0, &label);
                strong(ui, theme, 15.5, &value);
            });
        }
        ui.painter().vline(area.center().x, area.y_range(), Stroke::new(1.0_f32, theme.border));
    }
    if scene.app.preferences.is_element_visible("network-connection") {
        ui.add_space(4.0);
        let interface = snapshot.network.as_ref().map_or(language.t("Keine Verbindung").to_string(), |network| {
            language.f("Schnittstelle: {}", &[&network.interface])
        });
        let ping = snapshot
            .ping_milliseconds
            .map_or(language.t("Ping: nicht verfügbar").to_string(), |ms| language.f("Ping: {} ms", &[&ms]));
        split_row(
            ui,
            20.0,
            |ui| drop(one_line(ui, theme.regular(12.5), theme.muted, &interface)),
            |ui| drop(muted(ui, theme, 12.5, &ping)),
        );
    }
    if scene.app.preferences.is_element_visible("network-apps")
        && let Some(apps) = &snapshot.top_traffic
    {
        ui.add_space(4.0);
        if apps.is_empty() {
            muted(ui, theme, 12.5, language.t("Zurzeit kaum Verkehr"));
        }
        for app in apps {
            let name = program_name(language, &app.name);
            let received = format::rate(app.received_per_second);
            let sent = format::rate(app.sent_per_second);
            split_row(
                ui,
                20.0,
                |ui| drop(one_line(ui, theme.regular(12.5), theme.text, name)),
                |ui| {
                    let amounts = format!("↓ {}  ↑ {sent}", received.trim_end_matches(" MB/s"));
                    muted(ui, theme, 12.5, &amounts);
                },
            );
        }
    }
}

pub fn gpu(ui: &mut Ui, scene: &mut Scene) {
    let gpus: Vec<Gpu> = scene.app.selected_gpus().into_iter().cloned().collect();
    let load = gpus.first().and_then(|gpu| gpu.load);
    history_heading(ui, scene, scene.text.t("Grafik"), load, HistoryKind::Gpu);
    match gpus.as_slice() {
        [] => {
            let waiting = if scene.app.data.measured { "Keine Grafikkarte erkannt" } else { "GPU wird geladen" };
            muted(ui, scene.theme, 12.5, scene.text.t(waiting));
        }
        [only] => gpu_details(ui, scene, only),
        [first, second, ..] => {
            let area = ui.available_rect_before_wrap();
            let (left, right) = area.split_left_right_at_fraction(0.5);
            inside(ui, left.with_max_x(left.right() - 8.0), Layout::top_down(Align::Min), |ui| {
                ui.push_id(1, |ui| gpu_details(ui, scene, first));
            });
            inside(ui, right.with_min_x(right.left() + 8.0), Layout::top_down(Align::Min), |ui| {
                ui.push_id(2, |ui| gpu_details(ui, scene, second));
            });
        }
    }
}

fn gpu_details(ui: &mut Ui, scene: &Scene, gpu: &Gpu) {
    const MEGABYTE: u64 = 1024 * 1024;
    let (theme, language) = (scene.theme, scene.text);
    let shows = |element| scene.app.preferences.is_element_visible(element);
    if shows("gpu-meter") {
        load_meter(ui, scene, "grafik-last", gpu.load.unwrap_or(0.0));
    }
    if shows("gpu-name") {
        ui.add_space(3.0);
        one_line(ui, theme.regular(12.5), theme.muted, &gpu.model);
    }
    let megabytes = |bytes: u64| format!("{} MB", bytes / MEGABYTE);
    let clocks: Vec<String> = [
        gpu.core_clock.map(|clock| format!("Core {clock} MHz")),
        gpu.memory_clock.map(|clock| language.f("Speicher {} MHz", &[&clock])),
    ]
    .into_iter()
    .flatten()
    .collect();
    let values: Vec<(&str, String)> = [
        ("gpu-temperature", "Temperatur", gpu.temperature.map(|value| format!("{value:.0} °C"))),
        ("gpu-vram-used", "VRAM genutzt", gpu.memory_used.map(megabytes)),
        ("gpu-vram-total", "VRAM gesamt", gpu.memory_total.map(megabytes)),
        ("gpu-clocks", "Taktrate", (!clocks.is_empty()).then(|| clocks.join(" / "))),
    ]
    .into_iter()
    .filter(|(element, ..)| shows(element))
    .filter_map(|(_, label, value)| Some((label, value?)))
    .collect();
    ui.add_space(4.0);
    for pair in values.chunks(2) {
        ui.columns(2, |columns| {
            for (column, (label, value)) in columns.iter_mut().zip(pair) {
                column.spacing_mut().item_spacing.y = 1.0;
                text(column, theme, 11.0, language.t(label));
                one_line(column, theme.bold(12.5), theme.text, value);
            }
        });
    }
}

pub fn disks(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    card_heading(ui, theme, language.t("Speicher"), |_| {});
    let disks = &scene.app.data.snapshot.disks;
    if !scene.app.preferences.is_element_visible("disk-details") {
        return;
    }
    if disks.is_empty() {
        let state = if scene.app.data.measured { "Keine Laufwerke erkannt" } else { "Wird erkannt …" };
        empty_state(ui, theme, language.t(state));
        return;
    }
    let shown = &disks[..disks.len().min(4)];
    let height = (ui.available_height() / shown.len() as f32 - 6.0).clamp(22.0, 40.0);
    for disk in shown {
        let detail = language.f("{}% · {} frei", &[&format!("{:.0}", disk.used_percent()), &format::bytes(disk.free)]);
        split_row(
            ui,
            height,
            |ui| {
                ui.allocate_ui(vec2(34.0, 20.0), |ui| text(ui, theme, 12.5, &disk.mount));
                let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                paint_meter(ui.painter(), theme, area, disk.used_percent() / 100.0);
            },
            |ui| drop(strong(ui, theme, 12.0, &detail)),
        );
    }
}

pub fn system(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    card_heading(ui, theme, language.t("System"), |ui| status(ui, theme, language.t("Online")));
    if !scene.app.preferences.is_element_visible("system-details") {
        return;
    }
    let system = &scene.app.data.snapshot.system;
    let rows = [
        ("Gerät", system.host_name.clone()),
        ("Version", format!("{} {}", system.os_name, system.os_version)),
        ("Architektur", system.architecture.clone()),
        ("Plattform", format!("Windows · {}", system.os_name)),
        ("Laufzeit", format::uptime(system.uptime_seconds, language.english)),
    ];
    ui.spacing_mut().item_spacing.y = 2.0;
    let height = (ui.available_height() / rows.len() as f32 - 5.0).clamp(18.0, 26.0);
    for (index, (label, value)) in rows.iter().enumerate() {
        if index > 0 {
            separator(ui, theme);
        }
        split_row(
            ui,
            height,
            |ui| drop(text(ui, theme, 12.0, language.t(label))),
            |ui| drop(one_line(ui, theme.regular(12.0), theme.text, value)),
        );
    }
}

pub fn batteries(ui: &mut Ui, scene: &mut Scene) {
    let (theme, language) = (scene.theme, scene.text);
    let batteries = &scene.app.data.snapshot.batteries;
    let state = if batteries.is_empty() {
        language.t("Nicht verfügbar").to_string()
    } else {
        language.f("{} erkannt", &[&batteries.len()])
    };
    card_heading(ui, theme, language.t("Akkus"), |ui| status(ui, theme, &state));
    if !scene.app.preferences.is_element_visible("battery-devices") {
        return;
    }
    if batteries.is_empty() {
        let hint =
            "Windows meldet keine Geräteakkus. Manche Zubehörgeräte zeigen ihren Akkustand nur in der Hersteller-App.";
        empty_state(ui, theme, language.t(hint));
        return;
    }
    for battery in batteries {
        let note = if battery.charging {
            language.t("Lädt")
        } else if battery.percent <= 15 {
            language.t("Niedrig")
        } else {
            ""
        };
        split_row(
            ui,
            22.0,
            |ui| drop(text(ui, theme, 12.5, language.t(&battery.name))),
            |ui| {
                strong(ui, theme, 12.5, &format!("{}%", battery.percent));
                muted(ui, theme, 11.5, note);
            },
        );
        meter(ui, theme, f32::from(battery.percent) / 100.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cores_fill_the_card_for_any_count() {
        let area = vec2(297.0, 110.0);
        let columns = |count| core_columns(count, area, 2.0);
        assert_eq!([2, 4, 16].map(columns), [2, 4, 8]);
        for count in 1..=512 {
            let columns = columns(count);
            let rows = count.div_ceil(columns);
            assert!(area.x / columns as f32 > 4.0 && area.y / rows as f32 > 4.0, "{count}: {columns} × {rows}");
        }
    }
}
