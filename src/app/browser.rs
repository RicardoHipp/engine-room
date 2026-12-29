//! Zustand von SideBrows. Die Webseiten selbst gehören dem Fenster
//! (`window/webviews.rs`); hier stehen Tabs, Adressen und offene Aufträge.

use super::backend::BrowserEvent;
use crate::model::format::browser_target;

pub const START_PAGE: &str = "https://www.google.com";
pub const MAX_TABS: usize = 12;
const MAX_TITLE_LENGTH: usize = 60;

pub struct Tab {
    pub id: u64,
    /// Leer bedeutet "Neuer Tab".
    pub title: String,
    pub address: String,
    pub loading: bool,
}

/// Auftrag an die eingebettete Webseite.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowserAction {
    Open(String),
    Back,
    Forward,
    Reload,
}

#[derive(Default)]
pub struct Browser {
    pub tabs: Vec<Tab>,
    pub active: u64,
    pub address_input: String,
    /// Meldung neben der Adresszeile (deutsch, wird beim Anzeigen übersetzt).
    pub message: Option<&'static str>,
    pub actions: Vec<(u64, BrowserAction)>,
    pub focus_address: bool,
    next_id: u64,
}

impl Browser {
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == self.active)
    }

    pub fn open_tab(&mut self, address: &str) {
        if self.tabs.len() >= MAX_TABS {
            self.message = Some("Maximal 12 Tabs");
            return;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.tabs.push(Tab { id, title: String::new(), address: address.into(), loading: true });
        self.activate(id);
    }

    pub fn activate(&mut self, id: u64) {
        self.active = id;
        self.message = None;
        self.address_input = self.active_tab().map(|tab| tab.address.clone()).unwrap_or_default();
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.open_tab(START_PAGE);
        } else if self.active == id {
            self.activate(self.tabs[index.saturating_sub(1)].id);
        }
    }

    /// Öffnet, was in der Adresszeile steht (Adresse oder Suchbegriff).
    pub fn submit_address(&mut self) {
        let input = self.address_input.trim().to_string();
        if input.is_empty() {
            return;
        }
        match browser_target(&input) {
            Ok(address) => {
                self.message = None;
                self.address_input = address.clone();
                self.act(BrowserAction::Open(address));
            }
            Err(message) => self.message = Some(message),
        }
    }

    pub fn act(&mut self, action: BrowserAction) {
        self.actions.push((self.active, action));
    }

    pub fn handle(&mut self, id: u64, event: BrowserEvent) {
        if let BrowserEvent::OpenTab(address) = event {
            self.open_tab(&address);
            return;
        }
        let is_active = self.active == id;
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return;
        };
        match event {
            BrowserEvent::Title(title) => tab.title = title.chars().take(MAX_TITLE_LENGTH).collect(),
            BrowserEvent::Loading(loading) => tab.loading = loading,
            BrowserEvent::Address(address) => {
                if is_active {
                    self.address_input.clone_from(&address);
                }
                tab.address = address;
            }
            BrowserEvent::FocusAddress => self.focus_address = true,
            BrowserEvent::OpenTab(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_tabs_keeps_one_open() {
        let mut browser = Browser::default();
        browser.open_tab(START_PAGE);
        browser.open_tab("https://a.de");
        let second = browser.active;
        browser.close_tab(second);
        assert_eq!(browser.tabs.len(), 1);
        browser.close_tab(browser.active);
        assert_eq!(browser.active_tab().unwrap().address, START_PAGE);
        for _ in 0..20 {
            browser.open_tab(START_PAGE);
        }
        assert_eq!(browser.tabs.len(), MAX_TABS);
        assert!(browser.message.is_some());
    }

    #[test]
    fn address_line_searches_and_rejects_http() {
        let mut browser = Browser::default();
        browser.open_tab(START_PAGE);
        browser.address_input = "rust lernen".into();
        browser.submit_address();
        assert!(matches!(&browser.actions[0].1, BrowserAction::Open(url) if url.contains("google.com/search")));
        browser.address_input = "http://alt.de".into();
        browser.submit_address();
        assert_eq!(browser.actions.len(), 1);
        assert!(browser.message.is_some());
    }
}
