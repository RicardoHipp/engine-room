//! Der Modus "Karten verschieben": arbeitet auf einer Kopie, die erst beim
//! Speichern übernommen wird.

use crate::model::cards::{Card, ordered_cards};
use crate::model::layout::{
    SLOT_COLUMNS, SLOT_COUNT, Sizes, Slots, free_slot, initial_slots, reflow, span_of, visible_slots,
};
use crate::model::settings::{DEFAULT_CLOCK_POSITION, LayoutProfile, Preferences};

/// Welche Karte wo liegt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrangement {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub slots: Slots,
    pub sizes: Sizes,
    /// Karten bleiben liegen, auch wenn daneben Plätze frei sind.
    pub keep_gaps: bool,
}

impl Arrangement {
    pub fn of(preferences: &Preferences) -> Self {
        Self {
            order: preferences.card_order.clone(),
            hidden: preferences.hidden_cards.clone(),
            slots: preferences.card_slots.clone(),
            sizes: preferences.card_sizes.clone(),
            keep_gaps: preferences.card_gaps_kept,
        }
    }

    pub fn store(self, preferences: &mut Preferences) {
        preferences.card_order = self.order;
        preferences.hidden_cards = self.hidden;
        preferences.card_slots = self.slots;
        preferences.card_sizes = self.sizes;
        preferences.card_gaps_kept = self.keep_gaps;
    }

    /// Übernimmt, was das Profil festlegt.
    pub fn with_profile(mut self, profile: &LayoutProfile) -> Self {
        if let Some(order) = &profile.card_order {
            self.order.clone_from(order);
        }
        if let Some(hidden) = &profile.hidden_cards {
            self.hidden.clone_from(hidden);
        }
        if let Some(slots) = &profile.card_slots {
            self.slots.clone_from(slots);
            self.keep_gaps = profile.card_gaps_kept.unwrap_or(false);
        }
        if let Some(sizes) = &profile.card_sizes {
            self.sizes.clone_from(sizes);
        }
        self
    }

    pub fn to_profile(&self, id: String, name: String) -> LayoutProfile {
        LayoutProfile {
            id,
            name,
            card_order: Some(self.order.clone()),
            hidden_cards: Some(self.hidden.clone()),
            card_slots: Some(self.slots.clone()),
            card_sizes: Some(self.sizes.clone()),
            card_gaps_kept: Some(self.keep_gaps),
        }
    }

    /// Wechselt zwischen schmal und breit.
    pub fn toggle_size(&mut self, card: Card) {
        if !card.is_always_wide() {
            let size = if span_of(card, &self.sizes) == 2 { 1 } else { 2 };
            self.sizes.insert(card.key().to_string(), size);
        }
    }

    pub fn is_hidden(&self, card: Card) -> bool {
        self.hidden.iter().any(|key| key == card.key())
    }

    pub fn visible_cards(&self) -> Vec<Card> {
        ordered_cards(&self.order).into_iter().filter(|&card| !self.is_hidden(card)).collect()
    }
}

pub struct Arranging {
    pub draft: Arrangement,
    pub clock_position: u32,
    /// Karte, die gerade gezogen wird.
    pub dragged: Option<Card>,
    /// Um so viele Spalten rechts vom Anfang der Karte wurde sie angefasst.
    pub grab_offset: usize,
    /// Nur eine Karte wird direkt gezogen; beim Loslassen ist Schluss.
    pub is_direct: bool,
    pub message: Option<&'static str>,
}

impl Arranging {
    /// `shown` sind die Plätze, an denen die Karten gerade zu sehen sind; leer,
    /// wenn die Ansicht nicht ins Raster passt.
    pub fn start(current: Arrangement, shown: &Slots, clock_position: u32) -> Self {
        let mut arranging =
            Self { draft: current, clock_position, dragged: None, grab_offset: 0, is_direct: false, message: None };
        arranging.settle_cards(shown);
        arranging.place_missing_cards();
        arranging
    }

    /// Beginnt dort, wo die Karten gerade zu sehen sind.
    fn settle_cards(&mut self, shown: &Slots) {
        let draft = &mut self.draft;
        let visible = draft.visible_cards();
        if !shown.is_empty() && visible.iter().all(|card| shown.contains_key(card.key())) {
            draft.slots.extend(shown.clone());
        } else if !draft.slots.is_empty() {
            let any_hidden = !draft.hidden.is_empty();
            let shown = visible_slots(&visible, &draft.slots, &draft.sizes, any_hidden, draft.keep_gaps);
            draft.slots.extend(shown);
        }
    }

    pub fn grab(&mut self, card: Card, offset: usize) {
        self.dragged = Some(card);
        self.grab_offset = offset;
    }

    /// Jede sichtbare Karte braucht einen Platz.
    fn place_missing_cards(&mut self) {
        let visible = self.draft.visible_cards();
        if visible.iter().any(|card| !self.draft.slots.contains_key(card.key())) {
            self.draft.slots = initial_slots(&visible, &self.draft.sizes);
        }
    }

    pub fn move_to(&mut self, card: Card, slot: usize) {
        if self.apply(Some((card, self.slot_in_row(card, slot)))) {
            self.draft.keep_gaps = true;
        }
    }

    /// Breite Karten dürfen nicht über den rechten Rand ragen.
    fn slot_in_row(&self, card: Card, slot: usize) -> usize {
        let column = (slot % SLOT_COLUMNS).min(SLOT_COLUMNS - span_of(card, &self.draft.sizes));
        slot / SLOT_COLUMNS * SLOT_COLUMNS + column
    }

    pub fn hide(&mut self, card: Card) {
        if !self.draft.is_hidden(card) {
            self.draft.hidden.push(card.key().to_string());
        }
    }

    pub fn show(&mut self, card: Card) {
        self.draft.hidden.retain(|key| key != card.key());
        let taken: Vec<usize> = self.draft.slots.values().copied().collect();
        let free = (0..SLOT_COUNT).find(|slot| !taken.contains(slot)).unwrap_or(0);
        let previous = self.draft.clone();
        self.draft.slots.entry(card.key().to_string()).or_insert(free);
        if !self.apply(None) {
            self.draft = previous;
            self.hide(card);
        }
    }

    /// Blendet eine Karte auf einem freien Platz ein, möglichst bei `wanted`,
    /// ohne die übrigen zu verschieben. `false`, wenn sie nirgends hinpasst.
    pub fn add(&mut self, card: Card, wanted: Option<usize>) -> bool {
        let previous = self.draft.clone();
        self.draft.hidden.retain(|key| key != card.key());
        let visible = self.draft.visible_cards();
        if let Some(slot) = free_slot(card, &visible, &self.draft.slots, &self.draft.sizes, wanted) {
            self.draft.slots.insert(card.key().to_string(), slot);
        } else {
            // Einzelne Lücken reichen einer breiten Karte nicht; alle rücken zusammen.
            let slots = initial_slots(&visible, &self.draft.sizes);
            if slots.len() < visible.len() {
                self.draft = previous;
                self.message = Some("Für diese Größe sind keine freien Plätze verfügbar.");
                return false;
            }
            self.draft.slots.extend(slots);
        }
        self.draft.keep_gaps = true;
        true
    }

    /// `false`, wenn die Karte in der neuen Größe nicht hinpasst.
    pub fn toggle_size(&mut self, card: Card) -> bool {
        let previous = self.draft.sizes.clone();
        self.draft.toggle_size(card);
        let slot = self.draft.slots.get(card.key()).copied().unwrap_or(0);
        let fits = self.apply(Some((card, self.slot_in_row(card, slot))));
        if !fits {
            self.draft.sizes = previous;
        }
        fits
    }

    fn apply(&mut self, priority: Option<(Card, usize)>) -> bool {
        match reflow(&self.draft.slots, &self.draft.sizes, &self.draft.hidden, priority) {
            Some(slots) => {
                self.draft.slots = slots;
                self.message = None;
                true
            }
            None => {
                self.message = Some("Für diese Größe sind keine freien Plätze verfügbar.");
                false
            }
        }
    }

    pub fn reset(&mut self) {
        self.draft = Arrangement::of(&Preferences::first_start());
        self.clock_position = DEFAULT_CLOCK_POSITION;
        self.message = None;
        self.place_missing_cards();
    }

    /// Fertige Anordnung mit Reihenfolge nach Plätzen.
    pub fn finish(mut self) -> (Arrangement, u32) {
        let mut cards = ordered_cards(&self.draft.order);
        cards.sort_by_key(|card| self.draft.slots.get(card.key()).copied().unwrap_or(usize::MAX));
        self.draft.order = cards.into_iter().map(|card| card.key().to_string()).collect();
        (self.draft, self.clock_position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_hiding_and_resizing_keep_a_valid_grid() {
        let mut arranging = Arranging::start(Arrangement::default(), &Slots::new(), 50);
        assert!(!arranging.draft.keep_gaps);
        arranging.move_to(Card::Disk, 0);
        assert!(arranging.draft.keep_gaps);
        assert_eq!(arranging.draft.slots["disk-card"], 0);
        // Breite Karte am rechten Rand rutscht eine Spalte nach links.
        arranging.move_to(Card::Gpu, 9);
        assert_eq!(arranging.draft.slots["gpu-card"], 8);
        // Ohne die Claude-Karte sind es 15, davon vier breite: ein Platz von 20 ist frei.
        arranging.hide(Card::Claude);
        arranging.toggle_size(Card::Disk);
        assert_eq!(arranging.draft.sizes.get("disk-card"), Some(&2));
        arranging.toggle_size(Card::Cpu);
        assert!(arranging.message.is_some());
        assert_ne!(arranging.draft.sizes.get("cpu-card"), Some(&2));
        arranging.hide(Card::Clipboard);
        arranging.toggle_size(Card::Cpu);
        assert!(arranging.message.is_none());
        // Für die Zwischenablage ist jetzt kein Platz mehr.
        arranging.show(Card::Clipboard);
        assert!(arranging.draft.is_hidden(Card::Clipboard));
        let (arrangement, _) = arranging.finish();
        assert_eq!(arrangement.order.len(), Card::ALL.len());
    }

    #[test]
    fn added_cards_take_a_free_place() {
        let hidden = |cards: &[Card]| cards.iter().map(|card| card.key().to_string()).collect();
        let wide = Card::Audio;
        // Vier belegte Spalten, frei sind Platz 8 und die ganze fünfte Spalte.
        let slots: Slots = [(Card::Cpu, 0), (Card::Memory, 1), (Card::Network, 2), (Card::Disk, 3), (Card::Weather, 5)]
            .into_iter()
            .chain([(Card::Clipboard, 6), (Card::Discord, 7)])
            .map(|(card, slot)| (card.key().to_string(), slot))
            .collect();
        let shown: Vec<Card> = slots.keys().filter_map(|key| Card::from_key(key)).collect();
        let others: Vec<Card> = Card::ALL.into_iter().filter(|card| !shown.contains(card)).collect();
        let current = Arrangement { hidden: hidden(&others), ..Default::default() };
        let mut arranging = Arranging::start(current, &slots, 50);
        assert!(arranging.add(Card::Spotify, None));
        assert_eq!(arranging.draft.slots["spotify-card"], 8);
        assert!(arranging.add(wide, None));
        assert_eq!(arranging.draft.slots[wide.key()], 10);
        for (key, slot) in &slots {
            assert_eq!(arranging.draft.slots[key], *slot);
        }

        // Alle breit: Es passen nur zehn Karten.
        let sizes = Card::ALL.iter().map(|card| (card.key().to_string(), 2)).collect();
        let current = Arrangement { hidden: hidden(&Card::ALL[10..]), sizes, ..Default::default() };
        let mut arranging = Arranging::start(current, &Slots::new(), 50);
        assert!(!arranging.add(Card::ALL[10], None));
        assert!(arranging.draft.is_hidden(Card::ALL[10]) && arranging.message.is_some());
    }

    #[test]
    fn profile_overrides_only_what_it_contains() {
        let base =
            Arrangement { order: vec!["cpu-card".into()], hidden: vec!["disk-card".into()], ..Default::default() };
        let profile = LayoutProfile { hidden_cards: Some(Vec::new()), ..LayoutProfile::default() };
        let result = base.clone().with_profile(&profile);
        assert_eq!(result.order, base.order);
        assert!(result.hidden.is_empty());
    }
}
