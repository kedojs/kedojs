use rustc_hash::FxHashMap;
use std::any::TypeId;

use rust_jsc::JSClass;

pub struct ClassTable {
    pub classes: FxHashMap<TypeId, JSClass>,
}

impl Default for ClassTable {
    fn default() -> Self {
        Self {
            classes: FxHashMap::with_capacity_and_hasher(64, Default::default()),
        }
    }
}

impl ClassTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert<T: 'static>(&mut self, class: JSClass) {
        self.classes.insert(TypeId::of::<T>(), class);
    }

    pub fn get<T: 'static>(&self) -> Option<&JSClass> {
        self.classes.get(&TypeId::of::<T>())
    }

    pub fn remove<T: 'static>(&mut self) -> Option<JSClass> {
        self.classes.remove(&TypeId::of::<T>())
    }

    pub fn contains<T: 'static>(&self) -> bool {
        self.classes.contains_key(&TypeId::of::<T>())
    }

    pub fn iter(&self) -> impl Iterator<Item = &JSClass> {
        self.classes.values()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut JSClass> {
        self.classes.values_mut()
    }

    pub fn clear(&mut self) {
        self.classes.clear();
    }

    pub fn len(&self) -> usize {
        self.classes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.classes.is_empty()
    }
}
