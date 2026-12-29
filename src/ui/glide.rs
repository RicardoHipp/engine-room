//! Lässt angezeigte Werte nach jeder Messung kurz zum neuen Stand gleiten.

use std::time::Duration;

use egui::Ui;

const GLIDE_SECONDS: f64 = 0.45;
/// Jedes Bild kostet Rechenzeit; zwanzig je Sekunde wirken schon fließend.
const FRAME_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Default)]
struct Glide {
    from: Vec<f32>,
    to: Vec<f32>,
    started: f64,
}

impl Glide {
    fn is_moving(&self, now: f64) -> bool {
        self.from != self.to && now - self.started < GLIDE_SECONDS
    }

    fn at(&self, now: f64) -> Vec<f32> {
        if !self.is_moving(now) {
            return self.to.clone();
        }
        let progress = ((now - self.started) / GLIDE_SECONDS).clamp(0.0, 1.0) as f32;
        // Erst zügig, dann sanft auslaufend.
        let eased = 1.0 - (1.0 - progress).powi(3);
        self.from.iter().zip(&self.to).map(|(from, to)| from + (to - from) * eased).collect()
    }

    fn aim(&mut self, values: &[f32], now: f64) {
        if self.to == values {
            return;
        }
        // Eine andere Anzahl lässt sich nicht überblenden.
        self.from = if self.to.len() == values.len() { self.at(now) } else { values.to_vec() };
        self.to = values.to_vec();
        self.started = now;
    }
}

/// Liefert die Werte für dieses Bild und bestellt das nächste, solange sie sich bewegen.
pub fn glide(ui: &Ui, name: &str, values: &[f32]) -> Vec<f32> {
    let id = ui.id().with(("gleiten", name));
    let now = ui.input(|input| input.time);
    let mut glide: Glide = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    glide.aim(values, now);
    let shown = glide.at(now);
    if glide.is_moving(now) {
        ui.ctx().request_repaint_after(FRAME_INTERVAL);
    }
    ui.data_mut(|data| data.insert_temp(id, glide));
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_move_to_the_new_reading() {
        let mut glide = Glide::default();
        glide.aim(&[10.0, 50.0], 1.0);
        assert_eq!(glide.at(1.0), [10.0, 50.0], "die erste Messung steht sofort da");
        assert!(!glide.is_moving(1.0));

        glide.aim(&[90.0, 50.0], 3.0);
        assert_eq!(glide.at(3.0), [10.0, 50.0]);
        let halfway = glide.at(3.2);
        assert!(halfway[0] > 10.0 && halfway[0] < 90.0 && halfway[1] == 50.0);

        // Eine neue Messung mitten in der Bewegung macht dort weiter, wo die Balken stehen.
        glide.aim(&[0.0, 50.0], 3.2);
        assert_eq!(glide.at(3.2), halfway);
        assert_eq!(glide.at(3.2 + GLIDE_SECONDS), [0.0, 50.0]);
        assert!(!glide.is_moving(3.2 + GLIDE_SECONDS));
    }

    #[test]
    fn another_number_of_values_appears_at_once() {
        let mut glide = Glide::default();
        glide.aim(&[10.0], 0.0);
        glide.aim(&[20.0, 30.0], 1.0);
        assert_eq!(glide.at(1.0), [20.0, 30.0]);
    }
}
