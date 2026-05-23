use std::collections::HashMap;

use rust_jsc::{JSObject, ProtectedValue};

struct ProtectedPrototype {
    object: JSObject,
    _protection: ProtectedValue,
}

impl ProtectedPrototype {
    fn new(object: JSObject) -> Self {
        let protection = object.protected();
        Self {
            object,
            _protection: protection,
        }
    }
}

#[derive(Default)]
pub struct ProtoTable {
    prototypes: HashMap<String, ProtectedPrototype>,
}

impl ProtoTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, name: String, prototype: JSObject) {
        self.prototypes
            .insert(name, ProtectedPrototype::new(prototype));
    }

    pub fn get(&self, name: &str) -> Option<&JSObject> {
        self.prototypes.get(name).map(|prototype| &prototype.object)
    }

    pub fn remove(&mut self, name: &str) -> Option<JSObject> {
        self.prototypes
            .remove(name)
            .map(|prototype| prototype.object)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.prototypes.contains_key(name)
    }

    pub fn iter(&self) -> impl Iterator<Item = &JSObject> {
        self.prototypes.values().map(|prototype| &prototype.object)
    }

    pub fn clear(&mut self) {
        self.prototypes.clear();
    }

    pub fn len(&self) -> usize {
        self.prototypes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.prototypes.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.prototypes.keys()
    }
}
