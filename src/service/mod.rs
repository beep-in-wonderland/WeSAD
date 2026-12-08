use super::*;

use crate::io;
use crate::thread;

use crate::logging::{debug, error, info, warn};
use crate::webhook;
use crate::{Arc, Mutex};
use crate::{database, errors};

pub(super) mod listener;
pub(super) mod updater;

#[cfg(test)]
mod tests;

pub(super) enum ThreadHandle<T> {
    Updater(JoinHandle<T>),
    Listener(JoinHandle<T>),
}

impl ThreadHandle<Result<(), errors::Error>> {
    fn is_finished(&self) -> bool {
        match self {
            ThreadHandle::Updater(h) => h.is_finished(),
            ThreadHandle::Listener(h) => h.is_finished(),
        }
    }
}

/// The Service struct contains the environment paths for the program and the
/// runtime config (wesad.status). As well, it contains a wrapper for the sqlite
/// databse, which is futher wrapped by a Mutex and Arc for sharing across
/// threads.
///
/// `paths` and `runtime_config` are computed only once on startup. Cloning them
/// provides no worry of stale data.
///
/// As such, the running `service` instance will be cloned into both the
/// `listener` and `updater` threads so as to have an easy entrypoint into
/// some maintenance functions, such as `reload_configs(&self)`.
#[derive(Clone)]
pub struct Service {
    paths: io::ProgramPaths,
    session: Arc<Mutex<database::Session>>,
    runtime_config: io::RuntimeConfig,
}

impl Service {

    pub fn get_paths(&self) -> &io::ProgramPaths {
        &self.paths
    }
    
    /// Initialization function of the daemon only requires that the paths be 
    /// specified for this runtime.
    pub fn new(log_level: &logging::Level) -> Result<Self, errors::Error> {
        let paths = io::ProgramPaths::build_paths();

        // Initialize the logging system
        logging::init_logger(log_level);

        // Initialize persistent local db.
        let session = database::Session::init(&paths.get_persist())
            .expect("An unexpected error occurred initializing the database.");

        let config = io::RuntimeConfig::new(&paths);

        Ok(Self {
            paths,
            session: Arc::new(Mutex::new(session)),
            runtime_config: config,
        })
    }

    pub fn run(&mut self) -> Result<(), errors::Error> {
        // Read configs and store data in db
        if let Err(e) = io::webhooks_parse_all_configs(
            &self
        ) {
            error!(
                "Error occurred reading webhook configs. Consider investigating\
                and restarting the daemon: {e}"
            );
        }

        // Lock the session mutex and drop all orphaned values
        let session = self.session.lock().expect("poisoned");
        database::read::print_all_tags(&session)?;
        database::write::drop_orphaned_values(&session)?;
        drop(session);

        let (mut updater_handle, mut listener_handle) = self.get_runtime_threads()?;

        self.thread_handle_loop(&mut updater_handle, &mut listener_handle)?;

        Ok(())
    }

    pub fn reload_configs(&self) -> Result<(), errors::Error> {
        if let Err(e) = self.parse_all_configs() {
            error!(
                "Error occurred reading webhook configs. Consider investigating\
                and restarting the daemon: {e}"
            );
        };

        Ok(())
    }

    pub(crate) fn wait_lock<'a>(&'a self) -> MutexGuard<'a, database::Session> {
        loop {
            if let Ok(guard) = self.session.lock() {
                break guard; // Break the loop and return the MutexGuard
            } else {
                // Otherwise, main thread checks for mutex poison every second
                debug!("Mutex lock is blocked by poison. Waiting for cleanup...");
                thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }

    fn parse_all_configs(&self) -> Result<(), errors::Error>{
        io::webhooks_parse_all_configs(&self)
    }
    
    fn get_runtime_threads(
        &self,
    ) -> Result<
        (
            ThreadHandle<Result<(), errors::Error>>,
            ThreadHandle<Result<(), errors::Error>>,
        ),
        errors::Error,
    > {
        // Spawns a thread to continuously update webhooks with current database
        //  values
        let updater_handle =
            updater::run(self.clone())
                .expect("Program does nothing if this fails");

        // Spawns a thread to continuously listen for & execute database updates
        let listener_handle =
            listener::run(self.clone())
                .expect("Program does nothing if this fails");

        Ok((updater_handle, listener_handle))
    }

    fn thread_handle_loop(
        &mut self,
        updater: &mut ThreadHandle<Result<(), errors::Error>>,
        listener: &mut ThreadHandle<Result<(), errors::Error>>,
    ) -> Result<(), errors::Error> {
        loop {
            // Check if either handle has finished executing, which should only 
            // happen on a thread-unrecoverable error.
            if updater.is_finished() {
                warn!("Updater loop failed unexpectedly. Attempting to \
                    restart...");

                (*updater, *listener) = self
                    .recover_from_thread_failure()
                    .expect("Fatal - It is not possible to recover from the \
                        current state.");
            }

            if listener.is_finished() {
                warn!("HTTP listener failed unexpectedly. Attempting to \
                    restart...");

                (*updater, *listener) = self
                    .recover_from_thread_failure()
                    .expect("Fatal - It is not possible to recover from the \
                        current state.");
            }

            if self.session.is_poisoned() {
                warn!("Database mutex poisoned. Attempting to recover...");
                self.recover_poisoned_mutex()
                    .expect("Fatal - Mutex could not be recovered.");
            }

            // Put the loop to sleep and only check the thread every second
            debug!("Putting main thread to sleep for 1s...");
            thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    fn recover_poisoned_mutex(&self) -> Result<(), errors::Error> {
        if let Err(poison) = self.session.lock() {
            match database::Session::init(&self.paths.get_persist()) {
                Ok(session) => {
                    *(poison.into_inner()) = session;
                    self.session.clear_poison();
                    Ok(())
                },
                Err(e) => Err(e)
            }
        } else {
            // Poison wasn't real?
            unreachable!()
        }
    }
    
    fn recover_from_thread_failure(
        &mut self,
    ) -> Result<
        (
            ThreadHandle<Result<(), errors::Error>>,
            ThreadHandle<Result<(), errors::Error>>,
        ),
        errors::Error,
    > {
        // Get a new clean session object
        let session = database::Session::init(&self.paths.get_persist())
            .expect("Database could not be opened. Exiting.");

        // Put it into a new Arc<Mutex<>> and then send it into the daemon object
        self.session = Arc::new(Mutex::new(session));

        self.get_runtime_threads()
    }    
}
