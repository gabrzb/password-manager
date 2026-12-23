use std::sync::mpsc::{Receiver, Sender, channel};

use rune::{Tx, Waker};

use super::state::State;

type Done = Box<dyn FnOnce(&mut State, &mut Tx) + Send>;

/// Slow work runs off the UI thread and hands its result back to `poll`.
pub struct Jobs {
    sender: Sender<Done>,
    receiver: Receiver<Done>,
    pub waker: Option<Waker>,
    pub running: usize,
}

impl Default for Jobs {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Jobs { sender, receiver, waker: None, running: 0 }
    }
}

impl State {
    pub fn run<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut State, T, &mut Tx) + Send + 'static,
    ) {
        let (sender, waker) = (self.jobs.sender.clone(), self.jobs.waker.clone());
        self.jobs.running += 1;
        std::thread::spawn(move || {
            // A panic must still answer, or the screen would wait forever.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
            let _ = sender.send(Box::new(move |state, tx| match result {
                Ok(value) => done(state, value, tx),
                Err(_) => {
                    state.busy = false;
                    state.fail("Algo deu errado e a ação foi interrompida");
                }
            }));
            if let Some(waker) = waker {
                waker();
            }
        });
    }

    pub fn finish_jobs(&mut self, tx: &mut Tx) -> bool {
        let mut any = false;
        while let Ok(done) = self.jobs.receiver.try_recv() {
            self.jobs.running -= 1;
            done(self, tx);
            any = true;
        }
        any
    }
}
