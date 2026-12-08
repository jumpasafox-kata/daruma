//! Lock-free communication with the audio thread.
//!
//! The one rule this module exists for: the render callback never locks, never
//! allocates, and never waits. Everything here is a bounded ring of
//! preallocated slots moved between exactly two sides with atomics — the
//! producer writes its index, the consumer writes its own, and neither ever
//! looks at the other's without an acquire.
//!
//! Memory that the audio thread no longer wants is not freed there either:
//! commands, events and retired plugins are handed back through a `Dead` ring,
//! and a control thread drops them. Freeing on the audio thread is as bad as
//! allocating, and it is the part that is easy to miss.

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct Inner<T> {
    slots: UnsafeCell<Vec<MaybeUninit<T>>>,
    /// Written only by the producer.
    head: AtomicUsize,
    /// Written only by the consumer.
    tail: AtomicUsize,
    mask: usize,
}

// The two halves are each used by one thread; the interior cells are only
// touched by whoever owns the matching index.
unsafe impl<T: Send> Send for Inner<T> {}
unsafe impl<T: Send> Sync for Inner<T> {}

impl<T> Drop for Inner<T> {
    fn drop(&mut self) {
        // Both halves are gone, so no one is writing: drop what is still queued.
        let head = *self.head.get_mut();
        let tail = *self.tail.get_mut();
        let slots = self.slots.get_mut();
        let mut i = tail;
        while i != head {
            unsafe { slots[i & self.mask].assume_init_drop() };
            i = i.wrapping_add(1);
        }
    }
}

/// The writing half. Only one thread may hold it, which is why the command
/// path keeps it behind a short producer-side lock: several UI threads push,
/// the audio thread only ever pops.
pub struct Producer<T> {
    inner: Arc<Inner<T>>,
}

/// The reading half, used by the audio thread.
pub struct Consumer<T> {
    inner: Arc<Inner<T>>,
}

unsafe impl<T: Send> Send for Producer<T> {}
unsafe impl<T: Send> Send for Consumer<T> {}

/// A ring with `capacity` slots (rounded up to a power of two) and its two
/// halves. Nothing is allocated after this call.
pub fn ring<T>(capacity: usize) -> (Producer<T>, Consumer<T>) {
    let cap = capacity.max(2).next_power_of_two();
    let mut slots = Vec::with_capacity(cap);
    slots.resize_with(cap, MaybeUninit::uninit);
    let inner = Arc::new(Inner {
        slots: UnsafeCell::new(slots),
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
        mask: cap - 1,
    });
    (
        Producer {
            inner: inner.clone(),
        },
        Consumer { inner },
    )
}

impl<T> Producer<T> {
    /// Queue one value. `Err(value)` when the ring is full: no waiting, and the
    /// value comes back so the caller decides what to do with it (count it, leak
    /// it, or drop it on a thread that may free).
    pub fn push(&mut self, value: T) -> Result<(), T> {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) > self.inner.mask {
            return Err(value);
        }
        unsafe {
            let slots = &mut *self.inner.slots.get();
            slots[head & self.inner.mask].write(value);
        }
        self.inner
            .head
            .store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// How many values are queued. A snapshot: the consumer may move under it.
    pub fn len(&self) -> usize {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        head.wrapping_sub(tail)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn capacity(&self) -> usize {
        self.inner.mask + 1
    }
}

impl<T> Consumer<T> {
    /// Take the oldest value, or None when there is nothing to take. This is
    /// the call the audio thread makes, and it never blocks.
    pub fn pop(&mut self) -> Option<T> {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        let value = unsafe {
            let slots = &*self.inner.slots.get();
            slots[tail & self.inner.mask].assume_init_read()
        };
        self.inner
            .tail
            .store(tail.wrapping_add(1), Ordering::Release);
        Some(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn values_come_back_in_order() {
        let (mut tx, mut rx) = ring::<u32>(4);
        for i in 0..4 {
            assert!(tx.push(i).is_ok());
        }
        assert_eq!(
            tx.push(4).unwrap_err(),
            4,
            "a full ring hands the value back"
        );
        for i in 0..4 {
            assert_eq!(rx.pop(), Some(i));
        }
        assert_eq!(rx.pop(), None);
        // And the space is reusable.
        assert!(tx.push(9).is_ok());
        assert_eq!(rx.pop(), Some(9));
    }

    #[test]
    fn the_ring_rounds_up_and_reports_its_size() {
        let (tx, _rx) = ring::<u8>(5);
        assert_eq!(tx.capacity(), 8);
        assert!(tx.is_empty());
    }

    #[test]
    fn a_boxed_value_moves_without_a_copy() {
        // The rings carry pointers to heap values: what survives the trip is the
        // same allocation, which is what lets the audio thread hand memory back.
        let (mut tx, mut rx) = ring::<Box<[u8; 64]>>(8);
        let p = Box::new([7u8; 64]);
        let want = p.as_ref() as *const _;
        assert!(tx.push(p).is_ok());
        let got = rx.pop().expect("queued");
        assert_eq!(got.as_ref() as *const _ as *const [u8; 64], want);
        assert_eq!(got[0], 7);
    }

    #[test]
    fn producer_and_consumer_cross_threads_without_losing_anything() {
        const COUNT: usize = 50_000;
        let (mut tx, mut rx) = ring::<usize>(64);
        let done = Arc::new(AtomicBool::new(false));
        let producer_done = done.clone();
        let producer = std::thread::spawn(move || {
            let mut i = 0usize;
            while i < COUNT {
                if tx.push(i).is_ok() {
                    i += 1;
                }
                // A real producer would do other work here; spinning is what a
                // saturated ring looks like from the writing side.
            }
            producer_done.store(true, Ordering::Release);
        });
        let mut expect = 0usize;
        while expect < COUNT {
            match rx.pop() {
                Some(v) => {
                    assert_eq!(v, expect, "the ring reordered values");
                    expect += 1;
                }
                None => std::thread::yield_now(),
            }
        }
        producer.join().unwrap();
        assert!(done.load(Ordering::Acquire));
        assert!(rx.pop().is_none());
    }

    #[test]
    fn a_dropped_ring_frees_what_is_still_queued() {
        use std::sync::atomic::AtomicUsize;
        static LIVING: AtomicUsize = AtomicUsize::new(0);
        struct Counted;
        impl Counted {
            fn new() -> Self {
                LIVING.fetch_add(1, Ordering::SeqCst);
                Counted
            }
        }
        impl Drop for Counted {
            fn drop(&mut self) {
                LIVING.fetch_sub(1, Ordering::SeqCst);
            }
        }
        {
            let (mut tx, mut rx) = ring::<Counted>(4);
            for _ in 0..3 {
                assert!(tx.push(Counted::new()).is_ok());
            }
            assert_eq!(LIVING.load(Ordering::SeqCst), 3, "queued values are alive");
            drop(rx.pop());
            assert_eq!(
                LIVING.load(Ordering::SeqCst),
                2,
                "a popped value is ours to drop"
            );
            // The rest are still queued when the ring itself goes away.
        }
        assert_eq!(
            LIVING.load(Ordering::SeqCst),
            0,
            "the ring dropped what was left"
        );
    }
}
