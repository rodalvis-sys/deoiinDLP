use crate::ytdlp::{PlaylistEntry, PlaylistExpansion};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

fn default_enabled() -> bool {
    true
}

fn default_interval_minutes() -> u64 {
    360
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Subscription {
    pub id: u64,
    pub url: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_interval_minutes")]
    pub interval_minutes: u64,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub initialized: bool,
    #[serde(default)]
    pub last_checked: Option<i64>,
    #[serde(default)]
    pub known_urls: HashSet<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SubscriptionsStore {
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub items: Vec<Subscription>,
}

pub struct CheckOutcome {
    pub new_entries: Vec<PlaylistEntry>,
    pub baseline: bool,
    pub title: String,
}

impl SubscriptionsStore {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local").join("state"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("deoiindlp").join("subscriptions.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, text).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }

    pub fn add(&mut self, url: &str, name: &str, interval_minutes: u64) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.items.push(Subscription {
            id,
            url: url.trim().to_string(),
            name: name.trim().to_string(),
            interval_minutes: interval_minutes.max(1),
            enabled: true,
            initialized: false,
            last_checked: None,
            known_urls: HashSet::new(),
            last_error: None,
        });
        id
    }

    pub fn get(&self, id: u64) -> Option<&Subscription> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Subscription> {
        self.items.iter_mut().find(|item| item.id == id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.items.len() != before
    }

    pub fn due_ids(&self, now: i64) -> Vec<u64> {
        self.items
            .iter()
            .filter(|item| item.enabled)
            .filter(|item| match item.last_checked {
                None => true,
                Some(last) => {
                    now.saturating_sub(last) >= item.interval_minutes.saturating_mul(60) as i64
                }
            })
            .map(|item| item.id)
            .collect()
    }

    #[cfg(test)]
    pub fn mark_checked(&mut self, id: u64, now: i64) {
        if let Some(item) = self.get_mut(id) {
            item.last_checked = Some(now);
        }
    }

    pub fn apply_expansion(
        &mut self,
        id: u64,
        expansion: &PlaylistExpansion,
        now: i64,
    ) -> Option<CheckOutcome> {
        let item = self.get_mut(id)?;
        item.last_checked = Some(now);
        item.last_error = None;
        if item.name.trim().is_empty() && !expansion.title.trim().is_empty() {
            item.name = expansion.title.trim().to_string();
        }
        let mut new_entries = Vec::new();
        let baseline = !item.initialized;
        if baseline {
            item.initialized = true;
            for entry in &expansion.entries {
                item.known_urls.insert(entry.url.clone());
            }
        } else {
            for entry in &expansion.entries {
                if item.known_urls.insert(entry.url.clone()) {
                    new_entries.push(entry.clone());
                }
            }
        }
        Some(CheckOutcome {
            new_entries,
            baseline,
            title: item.name.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(url: &str) -> PlaylistEntry {
        PlaylistEntry {
            url: url.to_string(),
            title: url.to_string(),
            channel: String::new(),
            thumbnail: None,
        }
    }

    #[test]
    fn baseline_does_not_enqueue_existing_items() {
        let mut store = SubscriptionsStore::default();
        let id = store.add("https://example.com/playlist", "", 60);
        let expansion = PlaylistExpansion {
            title: "Canal".to_string(),
            entries: vec![entry("https://example.com/1"), entry("https://example.com/2")],
        };
        let outcome = store.apply_expansion(id, &expansion, 100).unwrap();
        assert!(outcome.baseline);
        assert!(outcome.new_entries.is_empty());
        assert_eq!(outcome.title, "Canal");
        let sub = store.get(id).unwrap();
        assert!(sub.initialized);
        assert_eq!(sub.last_checked, Some(100));
        assert_eq!(sub.known_urls.len(), 2);
    }

    #[test]
    fn subsequent_check_returns_only_new_items() {
        let mut store = SubscriptionsStore::default();
        let id = store.add("https://example.com/playlist", "Mi canal", 60);
        let first = PlaylistExpansion {
            title: "Canal".to_string(),
            entries: vec![entry("https://example.com/1")],
        };
        store.apply_expansion(id, &first, 100).unwrap();
        let second = PlaylistExpansion {
            title: "Canal".to_string(),
            entries: vec![entry("https://example.com/2"), entry("https://example.com/1")],
        };
        let outcome = store.apply_expansion(id, &second, 200).unwrap();
        assert!(!outcome.baseline);
        assert_eq!(
            outcome
                .new_entries
                .iter()
                .map(|entry| entry.url.as_str())
                .collect::<Vec<_>>(),
            vec!["https://example.com/2"]
        );
        assert_eq!(store.get(id).unwrap().known_urls.len(), 2);
    }

    #[test]
    fn computes_due_subscriptions_by_interval_and_enabled_state() {
        let mut store = SubscriptionsStore::default();
        let first = store.add("https://example.com/a", "", 60);
        let second = store.add("https://example.com/b", "", 120);
        assert_eq!(store.due_ids(100), vec![first, second]);
        store.mark_checked(first, 100);
        store.mark_checked(second, 100);
        assert!(store.due_ids(100 + 59 * 60).is_empty());
        assert_eq!(store.due_ids(100 + 60 * 60), vec![first]);
        store.get_mut(second).unwrap().enabled = false;
        assert_eq!(store.due_ids(100 + 600 * 60), vec![first]);
    }

    #[test]
    fn removes_subscriptions_and_records_errors() {
        let mut store = SubscriptionsStore::default();
        let id = store.add("https://example.com/a", "", 60);
        store.get_mut(id).unwrap().last_error = Some("fallo".to_string());
        assert!(store.get(id).unwrap().last_error.is_some());
        assert!(store.remove(id));
        assert!(!store.remove(id));
    }
}
