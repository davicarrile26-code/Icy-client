pub fn drop_later<T: Send + 'static>(value: T) {
    let spawned = std::thread::Builder::new()
        .name("mako-teardown".into())
        .spawn(move || drop(value));
    if let Err(error) = spawned {
        log::warn!("cannot start a teardown thread, dropping in place: {error}");
    }
}


/// Drops a large world off the main thread, then returns its freed allocator pages.
pub fn drop_world_later<T: Send + 'static>(value: T) {
    let spawned = std::thread::Builder::new()
        .name("mako-world-teardown".into())
        .spawn(move || {
            mako_sysmem::background::lower_current_thread();
            drop(value);
            mako_sysmem::release_freed_memory();
        });
    if let Err(error) = spawned {
        log::warn!("cannot start a world teardown thread, dropping in place: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use super::*;

    struct Slow {
        release: Receiver<()>,
        done: Sender<()>,
    }

    impl Drop for Slow {
        fn drop(&mut self) {
            let _ = self.release.recv_timeout(Duration::from_secs(10));
            let _ = self.done.send(());
        }
    }

    #[test]
    fn drop_later_returns_before_the_slow_drop_finishes() {
        let (release_tx, release) = channel();
        let (done, done_rx) = channel();
        drop_later(Slow { release, done });
        assert!(done_rx.try_recv().is_err());
        release_tx.send(()).expect("release");
        assert!(done_rx.recv_timeout(Duration::from_secs(10)).is_ok());
    }
}
