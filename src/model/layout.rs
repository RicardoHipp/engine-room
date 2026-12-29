//! Rasterberechnung: automatische Anordnung ("Smart Fit") und die freie
//! Anordnung auf 5×4 Plätzen.

use std::collections::{BTreeMap, BTreeSet};

use super::cards::Card;

pub const SLOT_COLUMNS: usize = 5;
pub const SLOT_ROWS: usize = 4;
pub const SLOT_COUNT: usize = SLOT_COLUMNS * SLOT_ROWS;
/// Ab dieser Rasterbreite gilt die gespeicherte Anordnung.
pub const MIN_WIDTH_FOR_SLOTS: f32 = 800.0;

pub type Slots = BTreeMap<String, usize>;
pub type Sizes = BTreeMap<String, u8>;

/// Lage einer Karte im Raster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub card: Card,
    pub column: usize,
    pub row: usize,
    pub span: usize,
}

#[derive(Debug)]
pub struct GridLayout {
    pub columns: usize,
    pub rows: usize,
    pub placements: Vec<Placement>,
}

impl GridLayout {
    /// Unbelegte Plätze als Spalte und Zeile.
    pub fn gaps(&self) -> Vec<(usize, usize)> {
        let is_free = |&(column, row): &(usize, usize)| {
            !self.placements.iter().any(|p| p.row == row && (p.column..p.column + p.span).contains(&column))
        };
        (0..self.rows).flat_map(|row| (0..self.columns).map(move |column| (column, row))).filter(is_free).collect()
    }
}

pub fn span_of(card: Card, sizes: &Sizes) -> usize {
    if card.is_always_wide() || sizes.get(card.key()) == Some(&2) { 2 } else { 1 }
}

fn fits(start: usize, span: usize, occupied: &BTreeSet<usize>) -> bool {
    start + span <= SLOT_COUNT
        && start % SLOT_COLUMNS + span <= SLOT_COLUMNS
        && (start..start + span).all(|cell| !occupied.contains(&cell))
}

/// Verteilt Karten der Reihe nach auf freie Plätze.
pub fn initial_slots(order: &[Card], sizes: &Sizes) -> Slots {
    let mut slots = Slots::new();
    let mut occupied = BTreeSet::new();
    for &card in order {
        let span = span_of(card, sizes);
        if let Some(start) = (0..SLOT_COUNT).find(|&start| fits(start, span, &occupied)) {
            slots.insert(card.key().to_string(), start);
            occupied.extend(start..start + span);
        }
    }
    slots
}

/// Freier Platz für eine weitere Karte. Vorrang hat, wo weder Zeile noch Spalte
/// dazukommt, danach die gewünschte Stelle.
pub fn free_slot(card: Card, visible: &[Card], slots: &Slots, sizes: &Sizes, wanted: Option<usize>) -> Option<usize> {
    let mut occupied = BTreeSet::new();
    for other in visible.iter().filter(|&&other| other != card) {
        if let Some(&start) = slots.get(other.key()) {
            occupied.extend(start..start + span_of(*other, sizes));
        }
    }
    let rows: BTreeSet<usize> = occupied.iter().map(|slot| slot / SLOT_COLUMNS).collect();
    let columns: BTreeSet<usize> = occupied.iter().map(|slot| slot % SLOT_COLUMNS).collect();
    let span = span_of(card, sizes);
    (0..SLOT_COUNT).filter(|&start| fits(start, span, &occupied)).min_by_key(|&start| {
        let new_row = usize::from(!rows.contains(&(start / SLOT_COLUMNS)));
        let first = start % SLOT_COLUMNS;
        let new_columns = (first..first + span).filter(|column| !columns.contains(column)).count();
        let is_elsewhere = wanted.is_some_and(|wanted| !(start..start + span).contains(&wanted));
        (new_row + new_columns, is_elsewhere, start)
    })
}

/// Ordnet die sichtbaren Karten überschneidungsfrei an. `priority` bekommt
/// seinen Wunschplatz zuerst. `None`, wenn nicht alles hineinpasst.
pub fn reflow(current: &Slots, sizes: &Sizes, hidden: &[String], priority: Option<(Card, usize)>) -> Option<Slots> {
    let is_hidden = |key: &str| hidden.iter().any(|name| name == key);
    let mut queue: Vec<(Card, usize)> = current
        .iter()
        .filter_map(|(key, &slot)| Some((Card::from_key(key)?, slot)))
        .filter(|(card, _)| !is_hidden(card.key()) && priority.map(|(first, _)| first) != Some(*card))
        .collect();
    queue.sort_by_key(|&(card, slot)| (slot, card.key()));
    if let Some((card, slot)) = priority.filter(|(card, _)| !is_hidden(card.key())) {
        queue.insert(0, (card, slot));
    }

    let mut occupied = BTreeSet::new();
    let mut next = Slots::new();
    for (card, preferred) in queue {
        let span = span_of(card, sizes);
        let start = std::iter::once(preferred)
            .chain((0..SLOT_COUNT).map(|offset| (preferred + offset) % SLOT_COUNT))
            .find(|&start| fits(start, span, &occupied))?;
        next.insert(card.key().to_string(), start);
        occupied.extend(start..start + span);
    }
    for (key, &slot) in current {
        if is_hidden(key) {
            next.insert(key.clone(), slot);
        }
    }
    Some(next)
}

/// Plätze, an denen die sichtbaren Karten zu sehen sind. Ohne `keep_gaps`
/// rücken sie in die Lücken ausgeblendeter Karten nach.
pub fn visible_slots(visible: &[Card], saved: &Slots, sizes: &Sizes, any_hidden: bool, keep_gaps: bool) -> Slots {
    if keep_gaps {
        // Karten ohne Platz kommen zuletzt an die Reihe.
        let wanted: Slots = visible
            .iter()
            .map(|card| (card.key().to_string(), saved.get(card.key()).copied().unwrap_or(SLOT_COUNT)))
            .collect();
        if let Some(slots) = reflow(&wanted, sizes, &[], None) {
            return slots;
        }
    }
    if !any_hidden {
        return saved.clone();
    }
    let mut ordered: Vec<Card> = visible.to_vec();
    ordered.sort_by_key(|card| saved.get(card.key()).copied().unwrap_or(0));
    let compact: Slots = ordered.iter().enumerate().map(|(index, card)| (card.key().to_string(), index)).collect();
    reflow(&compact, sizes, &[], None).unwrap_or_else(|| saved.clone())
}

/// Anordnung nach gespeicherten Plätzen; `None`, wenn eine sichtbare Karte fehlt.
pub fn slot_layout(
    visible: &[Card],
    saved: &Slots,
    sizes: &Sizes,
    any_hidden: bool,
    keep_gaps: bool,
) -> Option<GridLayout> {
    if saved.is_empty() {
        return None;
    }
    let slots = visible_slots(visible, saved, sizes, any_hidden, keep_gaps);
    let mut placements = visible
        .iter()
        .map(|&card| {
            let start = *slots.get(card.key())?;
            Some(Placement {
                card,
                column: start % SLOT_COLUMNS,
                row: start / SLOT_COLUMNS,
                span: span_of(card, sizes),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    // Leere Zeilen und Spalten fallen weg, damit die Karten den ganzen Platz nutzen.
    let used_rows: BTreeSet<usize> = placements.iter().map(|placement| placement.row).collect();
    let used_columns: BTreeSet<usize> = placements.iter().flat_map(|p| p.column..p.column + p.span).collect();
    for placement in &mut placements {
        placement.row = used_rows.range(..placement.row).count();
        placement.column = used_columns.range(..placement.column).count();
    }
    Some(GridLayout { columns: used_columns.len().max(1), rows: used_rows.len().max(1), placements })
}

/// Sucht die Spaltenzahl, bei der die Karten am größten und dichtesten liegen.
pub fn smart_fit(visible: &[Card], sizes: &Sizes, dual_gpu: bool, width: f32, height: f32, gap: f32) -> GridLayout {
    let max_columns = (((width + gap) / 230.0).floor() as usize).clamp(1, 5);
    let mut best: Option<(f32, GridLayout)> = None;
    for columns in 1..=max_columns {
        let (mut row, mut column, mut used_units) = (0, 0, 0);
        let mut placements = Vec::with_capacity(visible.len());
        for &card in visible {
            let wants_two = (card == Card::Gpu && dual_gpu) || span_of(card, sizes) == 2;
            let span = if wants_two && columns >= 2 { 2 } else { 1 };
            if column + span > columns {
                row += 1;
                column = 0;
            }
            placements.push(Placement { card, column, row, span });
            column += span;
            used_units += span;
            if column == columns {
                row += 1;
                column = 0;
            }
        }
        let rows = (row + usize::from(column > 0)).max(1);
        let cell_width = (width - gap * (columns - 1) as f32) / columns as f32;
        let cell_height = (height - gap * (rows - 1) as f32) / rows as f32;
        let utilization = used_units as f32 / (columns * rows) as f32;
        let score = (cell_width / 245.0).min(cell_height / 180.0).min(1.2)
            + utilization * 0.06
            + if columns >= 4 { 0.025 } else { 0.0 };
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, GridLayout { columns, rows, placements }));
        }
    }
    best.map(|(_, layout)| layout).unwrap_or(GridLayout { columns: 1, rows: 1, placements: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::cards::ordered_cards;
    use crate::model::settings::Preferences;

    fn assert_no_overlap(layout: &GridLayout) {
        let mut cells = BTreeSet::new();
        for placement in &layout.placements {
            assert!(placement.column + placement.span <= layout.columns);
            for offset in 0..placement.span {
                assert!(cells.insert((placement.row, placement.column + offset)), "{placement:?}");
            }
        }
    }

    #[test]
    fn smart_fit_places_all_cards_without_overlap() {
        for (width, height) in [(1864.0, 970.0), (1000.0, 600.0), (500.0, 900.0), (230.0, 300.0)] {
            let layout = smart_fit(&Card::ALL, &Sizes::new(), true, width, height, 12.0);
            assert_eq!(layout.placements.len(), Card::ALL.len());
            assert_no_overlap(&layout);
        }
    }

    #[test]
    fn default_order_fills_the_grid() {
        let fits = |cards: &[Card], sizes: &Sizes| {
            let layout = smart_fit(cards, sizes, false, 1864.0, 970.0, 12.0);
            assert_eq!((layout.columns, layout.rows), (SLOT_COLUMNS, SLOT_ROWS));
            layout.gaps()
        };
        assert!(fits(&Card::ALL, &Sizes::new()).is_empty());
        let first = Preferences::first_start();
        let mut cards = ordered_cards(&first.card_order);
        cards.retain(|card| !first.hidden_cards.iter().any(|key| key == card.key()));
        assert!(fits(&cards, &first.card_sizes).is_empty());
        assert_eq!(initial_slots(&cards, &first.card_sizes).len(), cards.len());
        // Ohne Claude Code bleibt nur der letzte Platz frei.
        assert_eq!(cards.pop(), Some(Card::Claude));
        assert_eq!(fits(&cards, &first.card_sizes), [(SLOT_COLUMNS - 1, SLOT_ROWS - 1)]);
    }

    #[test]
    fn initial_slots_never_split_wide_cards_across_rows() {
        let slots = initial_slots(&Card::ALL, &Sizes::new());
        for (key, start) in &slots {
            let span = span_of(Card::from_key(key).unwrap(), &Sizes::new());
            assert!(start % SLOT_COLUMNS + span <= SLOT_COLUMNS, "{key}");
        }
    }

    #[test]
    fn reflow_moves_others_out_of_the_way() {
        let slots = initial_slots(&[Card::Cpu, Card::Memory, Card::Network], &Sizes::new());
        let moved = reflow(&slots, &Sizes::new(), &[], Some((Card::Network, 0))).unwrap();
        assert_eq!(moved["network-card"], 0);
        assert_ne!(moved["cpu-card"], 0);
        let values: BTreeSet<_> = moved.values().collect();
        assert_eq!(values.len(), 3);
    }

    #[test]
    fn reflow_reports_when_nothing_fits() {
        let sizes: Sizes = Card::ALL.iter().map(|card| (card.key().to_string(), 2)).collect();
        let slots = initial_slots(&Card::ALL, &Sizes::new());
        assert!(reflow(&slots, &sizes, &[], None).is_none());
    }

    #[test]
    fn slot_layout_compacts_around_hidden_cards() {
        let slots = initial_slots(&Card::ALL, &Sizes::new());
        let visible: Vec<Card> = Card::ALL.into_iter().filter(|c| *c != Card::Cpu).collect();
        let layout = slot_layout(&visible, &slots, &Sizes::new(), true, false).unwrap();
        assert_no_overlap(&layout);
        let memory = layout.placements.iter().find(|p| p.card == Card::Memory).unwrap();
        assert_eq!((memory.row, memory.column), (0, 0));
    }

    #[test]
    fn slot_layout_keeps_gaps_when_moved_by_hand() {
        let slots = Slots::from([("cpu-card".into(), 3), ("memory-card".into(), 19)]);
        let find = |visible: &[Card], card| {
            let layout = slot_layout(visible, &slots, &Sizes::new(), true, true).unwrap();
            layout.placements.iter().find(|p| p.card == card).map(|p| (p.column, p.row)).unwrap()
        };
        // Leere Zeilen und Spalten fallen weg, die Lücken neben den Karten bleiben.
        assert_eq!(find(&[Card::Cpu, Card::Memory], Card::Cpu), (0, 0));
        assert_eq!(find(&[Card::Cpu, Card::Memory], Card::Memory), (1, 1));
        // Eine Karte ohne eigenen Platz verdrängt keine andere.
        let all = [Card::Cpu, Card::Memory, Card::Disk];
        assert_eq!(find(&all, Card::Memory), (2, 1));
        assert_eq!(find(&all, Card::Disk), (0, 0));
    }
}
