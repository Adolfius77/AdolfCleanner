//! Memoria corta para lo que cuesta calcular y se repite entre fotogramas.
use std::{collections::HashMap, hash::Hash};

/// Guarda lo usado hace poco con un tamaño máximo. Al llenarse, lo guardado pasa
/// a una segunda generación: lo que sigue en uso vuelve y el resto se olvida.
pub struct Recent<K, V> {
    now: HashMap<K, V>,
    before: HashMap<K, V>,
    limit: usize,
}
impl<K: Hash + Eq + Clone, V: Clone> Recent<K, V> {
    pub fn new(limit: usize) -> Self {
        Self {
            now: HashMap::new(),
            before: HashMap::new(),
            limit,
        }
    }
    pub fn get(&mut self, key: &K) -> Option<V> {
        if let Some(found) = self.now.get(key) {
            return Some(found.clone());
        }
        let found = self.before.remove(key)?;
        self.insert(key.clone(), found.clone());
        Some(found)
    }
    pub fn insert(&mut self, key: K, value: V) {
        if self.now.len() >= self.limit {
            self.before = std::mem::take(&mut self.now);
        }
        self.now.insert(key, value);
    }
    #[cfg(test)]
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.now.keys().chain(self.before.keys())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_is_in_use_and_forgets_the_rest() {
        let mut recent = Recent::new(4);
        recent.insert(0, "fijo");
        for i in 1..100 {
            recent.insert(i, "cifra");
            assert_eq!(recent.get(&0), Some("fijo"));
            assert!(recent.now.len() + recent.before.len() <= 8);
        }
        assert_eq!(recent.get(&99), Some("cifra"));
        assert_eq!(recent.get(&1), None);
    }
}
