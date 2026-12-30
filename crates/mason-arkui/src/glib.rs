//! What glib offers besides objects: a queue of callbacks, bytes and text helpers.

pub use crate::object::*;
use crate::platform::{wake, Wake};
pub use crate::wrapper;
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlFlow {
    Continue,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    Stop,
    Proceed,
}

/// Lower ones run first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Priority(i32);

impl Priority {
    pub const HIGH: Priority = Priority(-100);
    pub const DEFAULT: Priority = Priority(0);
    pub const HIGH_IDLE: Priority = Priority(100);
    pub const DEFAULT_IDLE: Priority = Priority(200);
}

struct Source {
    id: u32,
    due: i64,
    priority: Priority,
    interval: i64,
    run: Box<dyn FnMut() -> ControlFlow>,
}

thread_local! {
    static SOURCES: RefCell<Vec<Source>> = const { RefCell::new(Vec::new()) };
    static NEXT_SOURCE: Cell<u32> = const { Cell::new(1) };
    static TIMER: Cell<i64> = const { Cell::new(i64::MAX) };
}

/// Microseconds.
pub fn monotonic_time() -> i64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
    now.tv_sec as i64 * 1_000_000 + now.tv_nsec as i64 / 1000
}

pub struct SourceId(u32);

impl SourceId {
    pub fn remove(self) {
        SOURCES.with(|s| s.borrow_mut().retain(|s| s.id != self.0));
    }
}

fn add(delay: Duration, priority: Priority, run: Box<dyn FnMut() -> ControlFlow>) -> SourceId {
    let id = NEXT_SOURCE.with(|n| n.replace(n.get() + 1));
    let interval = delay.as_micros() as i64;
    let due = monotonic_time() + interval;
    SOURCES.with(|s| {
        s.borrow_mut().push(Source {
            id,
            due,
            priority,
            interval,
            run,
        })
    });
    schedule(due);
    SourceId(id)
}

fn schedule(due: i64) {
    if due < TIMER.with(Cell::get) {
        TIMER.with(|t| t.set(due));
        wake(Wake::Timer, (due - monotonic_time()).max(0) as f64 / 1000.0);
    }
}

pub fn idle_add_local_once(run: impl FnOnce() + 'static) -> SourceId {
    timeout_add_once(Duration::ZERO, Priority::DEFAULT_IDLE, run)
}

pub fn timeout_add_local_once(delay: Duration, run: impl FnOnce() + 'static) -> SourceId {
    timeout_add_once(delay, Priority::DEFAULT, run)
}

fn timeout_add_once(delay: Duration, priority: Priority, run: impl FnOnce() + 'static) -> SourceId {
    let mut run = Some(run);
    add(
        delay,
        priority,
        Box::new(move || {
            if let Some(run) = run.take() {
                run();
            }
            ControlFlow::Break
        }),
    )
}

pub fn idle_add_local_full(
    priority: Priority,
    run: impl FnMut() -> ControlFlow + 'static,
) -> SourceId {
    add(Duration::ZERO, priority, Box::new(run))
}

pub(crate) fn run_sources() {
    TIMER.with(|t| t.set(i64::MAX));
    let now = monotonic_time();
    let mut due: Vec<(Priority, i64, u32)> = SOURCES.with(|s| {
        s.borrow()
            .iter()
            .filter(|s| s.due <= now)
            .map(|s| (s.priority, s.due, s.id))
            .collect()
    });
    due.sort();
    for (_, _, id) in due {
        let source = SOURCES.with(|s| {
            let mut sources = s.borrow_mut();
            sources
                .iter()
                .position(|s| s.id == id)
                .map(|at| sources.remove(at))
        });
        let Some(mut source) = source else { continue };
        if (source.run)() == ControlFlow::Continue {
            source.due = monotonic_time() + source.interval;
            SOURCES.with(|s| s.borrow_mut().push(source));
        }
    }
    if let Some(due) = SOURCES.with(|s| s.borrow().iter().map(|s| s.due).min()) {
        schedule(due);
    }
}

pub struct MainContext;

impl MainContext {
    #[allow(clippy::should_implement_trait)]
    pub fn default() -> MainContext {
        MainContext
    }
    /// Runs it on this thread, the app's main one, once the script is done.
    pub fn invoke(&self, run: impl FnOnce() + 'static) {
        idle_add_local_once(run);
    }
}

#[derive(Clone)]
pub struct Bytes(Rc<Storage>);

enum Storage {
    Static(&'static [u8]),
    Owned(Box<dyn AsRef<[u8]>>),
}

impl Bytes {
    pub fn from_static(data: &'static [u8]) -> Bytes {
        Bytes(Rc::new(Storage::Static(data)))
    }
    pub fn from_owned(data: impl AsRef<[u8]> + 'static) -> Bytes {
        Bytes(Rc::new(Storage::Owned(Box::new(data))))
    }
}

impl From<&[u8]> for Bytes {
    fn from(data: &[u8]) -> Bytes {
        Bytes::from_owned(data.to_vec())
    }
}

impl<const N: usize> From<&[u8; N]> for Bytes {
    fn from(data: &[u8; N]) -> Bytes {
        Bytes::from_owned(data.to_vec())
    }
}

impl Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match &*self.0 {
            Storage::Static(data) => data,
            Storage::Owned(data) => (**data).as_ref(),
        }
    }
}

/// Skips what isn't base64, as glib does.
pub fn base64_decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for v in text.bytes().filter_map(value) {
        bits = bits << 6 | v as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    out
}

pub struct Uri;

impl Uri {
    pub fn unescape_string(text: &str, _illegal: Option<&str>) -> Option<String> {
        let bytes = text.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' {
                out.push(u8::from_str_radix(text.get(i + 1..i + 3)?, 16).ok()?);
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8(out).ok()
    }
}
