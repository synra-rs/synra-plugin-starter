//! Deterministic substitutes for the two host queries used by the ticket store.
use std::cell::Cell;

thread_local! {
    static MILLIS: Cell<u64> = const { Cell::new(0) };
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

pub(super) fn env_monotonic_ms() -> u64 {
    MILLIS.get()
}

pub(super) fn advance(ms: u64) {
    MILLIS.set(MILLIS.get() + ms);
}

pub(super) fn env_request_id() -> String {
    NEXT.set(NEXT.get() + 1);
    format!("wire-{}", NEXT.get())
}
