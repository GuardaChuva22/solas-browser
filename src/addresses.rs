//! Endereços salvos (importados de outros navegadores), para preencher formulários.
//! Ficam em `data/addresses.json`, cada um selado com Windows DPAPI.

use crate::passwords::{open, seal};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Address {
    pub id: String,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub company: String,
    pub street: String,
    pub district: String,
    pub city: String,
    pub state: String,
    pub zip: String,
    pub country: String,
}

impl Address {
    /// "Rua das Flores, 10 · Franca, SP" — ou o que houver.
    fn label(&self) -> String {
        let street = self.street.lines().next().unwrap_or("").to_string();
        let city = [self.city.as_str(), self.state.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        let v: Vec<String> = [street, city, self.email.clone(), self.phone.clone()].into_iter().filter(|s| !s.is_empty()).take(2).collect();
        v.join(" · ")
    }
}

pub struct Book {
    path: PathBuf,
    list: Vec<Address>,
}

impl Book {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("addresses.json");
        let raw: Vec<String> = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Book { path, list: raw.iter().filter_map(|s| serde_json::from_str(&open(s)).ok()).collect() }
    }

    pub fn save(&self) {
        let raw: Vec<String> = self.list.iter().filter_map(|a| serde_json::to_string(a).ok()).map(|s| seal(&s)).collect();
        // Selo vazio = o Windows recusou: não troca um arquivo bom por um que não abre.
        if raw.iter().any(String::is_empty) {
            return;
        }
        if let Ok(s) = serde_json::to_string(&raw) {
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Guarda se for novo e tiver algo além do nome.
    pub fn add(&mut self, mut a: Address) -> bool {
        a.id = String::new();
        let empty = [&a.street, &a.zip, &a.city, &a.email, &a.phone].iter().all(|s| s.is_empty());
        if empty || self.list.iter().any(|x| Address { id: String::new(), ..x.clone() } == a) {
            return false;
        }
        let n = self.list.iter().filter_map(|x| x.id.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        a.id = n.to_string();
        self.list.push(a);
        true
    }

    pub fn remove(&mut self, id: &str) {
        self.list.retain(|a| a.id != id);
    }

    fn items(&self) -> Vec<Value> {
        self.list.iter().map(|a| json!({ "id": a.id, "name": a.name, "label": a.label() })).collect()
    }

    pub fn view(&self) -> Value {
        json!({ "t": "addrList", "items": self.items() })
    }

    pub fn choices(&self) -> Option<Value> {
        (!self.list.is_empty()).then(|| json!({ "solasAddr": "list", "items": self.items() }))
    }

    pub fn fill(&self, id: &str) -> Option<Value> {
        self.list.iter().find(|a| a.id == id).map(|a| json!({ "solasAddr": "fill", "v": a }))
    }
}

pub const TAB_JS: &str = include_str!("tab_address.js");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarda_selado_e_sem_repetir() {
        let dir = std::env::temp_dir().join(format!("solas-addr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = Address { name: "Ana".into(), street: "Rua A, 1".into(), city: "Franca".into(), state: "SP".into(), ..Default::default() };
        let mut b = Book::load(&dir);
        assert!(b.add(a.clone()) && !b.add(a));
        assert!(!b.add(Address { name: "Só nome".into(), ..Default::default() }));
        b.save();
        assert!(!std::fs::read_to_string(dir.join("addresses.json")).unwrap().contains("Rua A"));
        let b = Book::load(&dir);
        assert_eq!(b.view()["items"][0]["label"], "Rua A, 1 · Franca, SP");
        assert_eq!(b.fill("1").unwrap()["v"]["name"], "Ana");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
