//! Tells when the next picture goes to the screen, for whatever we paint while it moves.
use crate::util::thread;
use crate::Post;
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::DwmFlush;

pub struct Beat(SyncSender<()>);
impl Beat {
    pub fn new(post: Post<()>) -> Beat {
        // One place is enough: whoever asks twice before the next picture means the same one.
        let (tx, rx) = sync_channel::<()>(1);
        thread("beat", move || {
            let mut last = Instant::now();
            while rx.recv().is_ok() {
                let _ = unsafe { DwmFlush() };
                // Where Windows does not wait for that, we do.
                let gone = last.elapsed();
                if gone < Duration::from_millis(3) {
                    std::thread::sleep(Duration::from_millis(8));
                }
                last = Instant::now();
                post(());
            }
        });
        Beat(tx)
    }
    /// Say once when the next picture is due.
    pub fn next(&self) {
        // Nobody left to say it: then nothing moves, and everything is where it belongs with the next change.
        let _: Result<(), TrySendError<()>> = self.0.try_send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    #[test]
    fn it_says_so_once_for_every_question() {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let b = Beat::new(Arc::new(move |()| tx.lock().unwrap().send(()).unwrap_or_default()));
        for _ in 0..5 {
            b.next();
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert!(rx.recv_timeout(Duration::from_millis(80)).is_err(), "nobody has asked");
    }
}
