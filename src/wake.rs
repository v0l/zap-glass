use std::sync::{Arc, Mutex};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct WakeSlot(Mutex<Option<Wake>>);

impl WakeSlot {
    pub fn set(&self, wake: Wake) {
        if let Ok(mut w) = self.0.lock() {
            *w = Some(wake);
        }
    }

    pub fn wake(&self) {
        if let Ok(w) = self.0.lock()
            && let Some(f) = w.as_ref()
        {
            f();
        }
    }

    pub fn shared() -> Arc<WakeSlot> {
        Arc::new(WakeSlot::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn a_slot_does_nothing_until_it_is_set_and_wakes_afterwards() {
        let slot = WakeSlot::shared();
        slot.wake();
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        slot.set(Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        slot.wake();
        slot.wake();
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }
}
