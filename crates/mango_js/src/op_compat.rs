//! Lightweight `TypeMap`-backed `OpState` shared by all Mango DOM and Web API ops.

use std::any::{Any, TypeId};
use std::collections::HashMap;

#[derive(Default)]
pub struct OpState {
    map: HashMap<TypeId, Box<dyn Any>>,
}

impl OpState {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn put<T: 'static>(&mut self, val: T) {
        self.map.insert(TypeId::of::<T>(), Box::new(val));
    }

    #[allow(clippy::should_implement_trait)]
    pub fn borrow<T: 'static>(&self) -> &T {
        self.try_borrow::<T>()
            .expect("OpState missing requested type")
    }

    #[allow(clippy::should_implement_trait)]
    pub fn borrow_mut<T: 'static>(&mut self) -> &mut T {
        self.try_borrow_mut::<T>()
            .expect("OpState missing requested type")
    }

    pub fn has<T: 'static>(&self) -> bool {
        self.map.contains_key(&TypeId::of::<T>())
    }

    pub fn try_borrow<T: 'static>(&self) -> Option<&T> {
        self.map
            .get(&TypeId::of::<T>())
            .and_then(|v| v.downcast_ref::<T>())
    }

    pub fn try_borrow_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.map
            .get_mut(&TypeId::of::<T>())
            .and_then(|v| v.downcast_mut::<T>())
    }
}
