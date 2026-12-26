use std::sync::mpsc::{SendError, Sender};
use std::sync::{Arc, Mutex};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Default)]
pub struct WakeSlot(Arc<Mutex<Option<Wake>>>);

impl WakeSlot {
    pub fn new() -> WakeSlot {
        WakeSlot::default()
    }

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

    pub fn armed(&self) -> bool {
        self.0.lock().is_ok_and(|w| w.is_some())
    }
}

pub struct Outbox<T> {
    tx: Sender<T>,
    wake: WakeSlot,
}

impl<T> Outbox<T> {
    pub fn new(tx: Sender<T>, wake: WakeSlot) -> Outbox<T> {
        Outbox { tx, wake }
    }

    pub fn send(&self, value: T) -> Result<(), SendError<T>> {
        let out = self.tx.send(value);
        if out.is_ok() {
            self.wake.wake();
        }
        out
    }
}

impl<T> Clone for Outbox<T> {
    fn clone(&self) -> Outbox<T> {
        Outbox {
            tx: self.tx.clone(),
            wake: self.wake.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;

    fn counter() -> (Arc<AtomicUsize>, Wake) {
        let n = Arc::new(AtomicUsize::new(0));
        let c = n.clone();
        (
            n,
            Arc::new(move || {
                c.fetch_add(1, Ordering::SeqCst);
            }),
        )
    }

    #[test]
    fn a_slot_does_nothing_until_it_is_set_and_wakes_afterwards() {
        let slot = WakeSlot::new();
        assert!(!slot.armed());
        slot.wake();
        let (n, wake) = counter();
        slot.set(wake);
        assert!(slot.armed());
        slot.wake();
        slot.wake();
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_clone_of_the_slot_shares_the_one_wake() {
        let slot = WakeSlot::new();
        let other = slot.clone();
        let (n, wake) = counter();
        slot.set(wake);
        other.wake();
        slot.wake();
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_outbox_wakes_once_for_each_delivered_result() {
        let slot = WakeSlot::new();
        let (n, wake) = counter();
        slot.set(wake);
        let (tx, rx) = channel::<u32>();
        let out = Outbox::new(tx, slot);
        out.send(1).unwrap();
        out.send(2).unwrap();
        drop(rx);
        assert!(out.send(3).is_err());
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }
}
