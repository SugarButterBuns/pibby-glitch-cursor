//! A background thread that does everything with the system's cursors, so the animations never
//! pause for it. It works through one thing at a time: a check can't get in the way of an install.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::Result;

use crate::backend::{Snapshot, System};

/// How often to look for changes made in the system settings.
const CHECK_EVERY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install { backup_first: bool },
    Uninstall,
    Restore,
}

pub enum Event {
    /// A regular check, sent only if something is different from last time.
    Changed(Snapshot),
    /// An action is done, or failed with this message.
    Finished { action: Action, error: Option<String>, now: Option<Snapshot> },
    /// The thread is gone. Should never happen.
    Lost,
}

pub struct Worker {
    actions: Option<Sender<Action>>,
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
    busy: bool,
}

impl Worker {
    /// `known` is what the window shows already. `wake` is called when there is an event to pick up.
    pub fn start(system: System, known: Snapshot, wake: impl Fn() + Send + 'static) -> Self {
        let (actions, inbox) = mpsc::channel();
        let (outbox, events) = mpsc::channel();
        let thread = std::thread::spawn(move || work(&system, known, &inbox, &outbox, &wake));
        Self { actions: Some(actions), events, thread: Some(thread), busy: false }
    }

    /// Whether an action is still running.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn start_action(&mut self, action: Action) {
        // Sending fails only if the thread is gone, which `next_event` reports
        self.busy = self.actions.as_ref().is_some_and(|a| a.send(action).is_ok());
    }

    pub fn next_event(&mut self) -> Option<Event> {
        let event = match self.events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Disconnected) if self.actions.is_some() => {
                self.actions = None; // report it once
                Event::Lost
            }
            Err(_) => return None,
        };
        if !matches!(event, Event::Changed(_)) {
            self.busy = false;
        }
        Some(event)
    }
}

impl Drop for Worker {
    /// Closing the window must not cut an install or restore short.
    fn drop(&mut self) {
        self.actions = None; // tells the thread to stop when it's done
        if let Some(thread) = self.thread.take().filter(|_| self.busy) {
            let _ = thread.join();
        }
    }
}

fn work(system: &System, mut known: Snapshot, inbox: &Receiver<Action>, outbox: &Sender<Event>, wake: &dyn Fn()) {
    loop {
        let event = match inbox.recv_timeout(CHECK_EVERY) {
            Ok(action) => {
                let error = run(system, action).err().map(|e| format!("{e:#}"));
                let now = system.snapshot().ok();
                known = now.clone().unwrap_or(known);
                Event::Finished { action, error, now }
            }
            Err(RecvTimeoutError::Timeout) => match system.snapshot() {
                Ok(now) if now != known => {
                    known = now.clone();
                    Event::Changed(now)
                }
                _ => continue, // nothing new, or a failed read: try again next time
            },
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if outbox.send(event).is_err() {
            return;
        }
        wake();
    }
}

fn run(system: &System, action: Action) -> Result<()> {
    match action {
        Action::Install { backup_first } => {
            if backup_first {
                system.backup()?;
            }
            system.install()
        }
        Action::Uninstall => system.uninstall(),
        Action::Restore => system.restore(),
    }
}
