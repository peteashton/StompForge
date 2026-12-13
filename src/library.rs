//! The user's own parts and enclosure sizes, kept between projects.

use crate::model::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub parts: Vec<Part>,
    /// Custom sizes, and edited versions of built-in ones (same name).
    pub enclosures: Vec<Enclosure>,
    /// Built-in sizes the user has deleted.
    pub hidden: Vec<String>,
}

impl Library {
    /// Every size on offer, portrait or as the user entered it.
    pub fn sizes(&self) -> Vec<Enclosure> {
        let built_in = enclosures();
        let mut out: Vec<Enclosure> = built_in
            .iter()
            .filter(|b| !self.hidden.contains(&b.name))
            .map(|b| self.enclosures.iter().find(|e| e.name == b.name).unwrap_or(b).clone())
            .collect();
        out.extend(self.enclosures.iter().filter(|e| built_in.iter().all(|b| b.name != e.name)).cloned());
        // Smallest first; the user's own sizes take their place in the list.
        out.sort_by(|a, b| a.volume().total_cmp(&b.volume()));
        out
    }

    pub fn contains(&self, name: &str) -> bool {
        self.sizes().iter().any(|e| e.name == name)
    }

    /// Store a size. `replacing` names the entry being changed, which is
    /// renamed if the new name differs; `None` adds a new entry.
    pub fn save(&mut self, replacing: Option<&str>, e: &Enclosure) -> Result<(), String> {
        let mut e = e.upright();
        e.name = e.name.trim().to_string();
        if e.name.is_empty() {
            return Err("Give the enclosure a name".into());
        }
        if replacing != Some(e.name.as_str()) && self.contains(&e.name) {
            return Err(format!("There is already an enclosure called {}", e.name));
        }
        if let Some(old) = replacing.filter(|&old| old != e.name) {
            self.delete(old);
        }
        self.hidden.retain(|n| n != &e.name);
        match self.enclosures.iter_mut().find(|x| x.name == e.name) {
            Some(x) => *x = e,
            None => self.enclosures.push(e),
        }
        Ok(())
    }

    pub fn delete(&mut self, name: &str) {
        self.enclosures.retain(|e| e.name != name);
        if enclosures().iter().any(|b| b.name == name) && !self.hidden.iter().any(|n| n == name) {
            self.hidden.push(name.to_string());
        }
    }

    /// Bring back the built-in sizes as shipped; custom sizes are kept.
    pub fn restore_built_in(&mut self) {
        self.hidden.clear();
        let built_in = enclosures();
        self.enclosures.retain(|e| built_in.iter().all(|b| b.name != e.name));
    }

    pub fn built_in_changed(&self) -> bool {
        !self.hidden.is_empty() || enclosures().iter().any(|b| self.enclosures.iter().any(|e| e.name == b.name))
    }
}
