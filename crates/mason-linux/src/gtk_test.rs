//! Runs GTK test code on one thread: GTK refuses to initialize from a second one.

use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

type Job = Box<dyn FnOnce() + Send>;

static GTK_THREAD: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

/// Runs `f` on the GTK thread and re-raises its panic in the calling test.
pub fn on_gtk(f: impl FnOnce() + Send + 'static) {
    let (done, result) = channel();
    let job: Job = Box::new(move || {
        let _ = done.send(catch_unwind(AssertUnwindSafe(f)));
    });
    let jobs = GTK_THREAD.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            gtk::init().expect("gtk");
            for job in rx {
                job();
            }
        });
        Mutex::new(tx)
    });
    jobs.lock().unwrap().send(job).unwrap();
    if let Err(panic) = result.recv().unwrap() {
        resume_unwind(panic);
    }
}
