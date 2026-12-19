use crate::io;
use crate::thread;

use crate::logging::{self, debug, error, info, warn};
use crate::webhook;
use crate::{Arc, Mutex, MutexGuard};
use crate::{database, errors};

pub(super) mod listener;
pub(super) mod updater;

pub(super) enum ThreadHandle<T> {
    Updater(thread::JoinHandle<T>),
    Listener(thread::JoinHandle<T>),
}

impl ThreadHandle<Result<(), errors::Error>> {
    fn is_finished(&self) -> bool {
        match self {
            ThreadHandle::Updater(h) => h.is_finished(),
            ThreadHandle::Listener(h) => h.is_finished(),
        }
    }
}

pub struct ServiceBuilder {
    log_level: Option<logging::Level>,
    endpoint_ip: io::EndpointIP,
    endpoint_port: io::EndpointPort,
    testing_db: bool,
    configs: Option<Vec<json::JsonValue>>,
}

impl Default for ServiceBuilder {
    fn default() -> Self {
        Self {
            log_level: Some(logging::Level::Warn),
            endpoint_ip: io::EndpointIP::default(),
            endpoint_port: io::EndpointPort::default(),
            testing_db: false,
            configs: None,
        }
    }
}

impl ServiceBuilder {
    pub fn new() -> Self {
        ServiceBuilder::default()
    }

    pub fn with_logging_level(&mut self, level: &Option<logging::Level>) -> &mut Self {
        self.log_level = *level;
        self
    }

    pub fn with_endpoint_ip(&mut self, ip: &io::EndpointIP) -> &mut Self {
        self.endpoint_ip = ip.clone();
        self
    }

    pub fn with_endpoint_port(&mut self, port: &io::EndpointPort) -> &mut Self {
        self.endpoint_port = *port;
        self
    }

    pub fn with_testing_db(&mut self) -> &mut Self {
        self.testing_db = true;
        self
    }

    pub fn build(&mut self) -> Service {
        Service::new(
            self.log_level,
            std::mem::take(&mut self.endpoint_ip),
            self.endpoint_port,
            self.testing_db,
        )
        .unwrap()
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
pub struct Service {
    inner: Arc<ServiceInner>,
}

impl Service {
    /// Creates a new Service instance for running WeSAD.
    ///
    /// The Service instance contains only an `inner: Arc<Service>` field. The inner
    /// field contains the `paths`, `session`, `endpoint` details.
    pub fn new(
        log_level: Option<logging::Level>,
        endpoint_ip: io::EndpointIP,
        endpoint_port: io::EndpointPort,
        testing_db: bool,
    ) -> Result<Self, errors::Error> {
        let paths = io::ProgramPaths::build_paths();

        // Initialize the logging system if requested
        if let Some(level) = log_level {
            logging::init_logger(&level);
        }

        // Initialize the database depending if the testing `in_mem` flag is enabled
        let session = if testing_db {
            debug!("Using in-memory database");
            let db = sqlite::Connection::open(":memory:").unwrap();
            database::Session::from_test_handle(db)
                .expect("Testing db should be statically parsable")
        } else {
            debug!("Using persistent database");
            // Otherwise, initialize based on regular location
            database::Session::init(paths.get_persist())
                .expect("An unexpected error occurred initializing the database.")
        };

        // Init the IP:port endpoint
        let endpoint = io::EndpointAddress::new(endpoint_ip, endpoint_port);

        Ok(Self {
            inner: Arc::new(ServiceInner {
                paths,
                session: Mutex::new(session),
                endpoint: Mutex::new(endpoint),
                testing: testing_db,
            }),
        })
    }

    pub fn get_inner(&self) -> &Arc<ServiceInner> {
        &self.inner
    }

    pub fn clone_inner(&self) -> Arc<ServiceInner> {
        Arc::clone(&self.inner)
    }

    pub fn run(&mut self) -> Result<(), errors::Error> {
        if self.inner.testing == false {
            // Read configs and store data in db
            if let Err(e) = io::webhooks_parse_all_configs(&self.inner) {
                error!(
                    "Error occurred reading webhook configs. Consider investigating\
                    and restarting the daemon: {e}"
                );
            }
        }

        // Lock the session mutex and drop all orphaned values
        let session = self.inner.session.lock().expect("poisoned");
        database::read::print_all_tags(&session)?;
        database::write::drop_orphaned_values(&session)?;
        drop(session);

        debug!("Starting thread handles");
        let (mut updater_handle, mut listener_handle) = self.get_runtime_threads()?;

        self.thread_handle_loop(&mut updater_handle, &mut listener_handle)?;

        Ok(())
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
            updater::run(Arc::clone(&self.inner)).expect("Program does nothing if this fails");

        // Spawns a thread to continuously listen for & execute database updates
        let listener_handle =
            listener::run(Arc::clone(&self.inner)).expect("Program does nothing if this fails");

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
                warn!(
                    "Updater loop failed unexpectedly. Attempting to \
                    restart..."
                );

                (*updater, *listener) = self.recover_from_thread_failure().expect(
                    "Fatal - It is not possible to recover from the \
                        current state.",
                );
            }

            if listener.is_finished() {
                warn!(
                    "HTTP listener failed unexpectedly. Attempting to \
                    restart..."
                );

                (*updater, *listener) = self.recover_from_thread_failure().expect(
                    "Fatal - It is not possible to recover from the \
                        current state.",
                );
            }

            if self.inner.session.is_poisoned() {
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
        if let Err(poison) = self.inner.session.lock() {
            match database::Session::init(self.inner.paths.get_persist()) {
                Ok(session) => {
                    *(poison.into_inner()) = session;
                    self.inner.session.clear_poison();
                    Ok(())
                }
                Err(e) => Err(e),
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
        if self.inner.session.lock().is_err() {
            self.recover_poisoned_mutex()
                .expect("Could not recover poisoned mutex");
        }

        self.get_runtime_threads()
    }
}

pub struct ServiceInner {
    paths: io::ProgramPaths,
    session: Mutex<database::Session>,
    endpoint: Mutex<io::EndpointAddress>,
    testing: bool,
}

impl ServiceInner {
    pub fn get_paths(&self) -> &io::ProgramPaths {
        &self.paths
    }

    pub fn is_testing(&self) -> &bool {
        &self.testing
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

    fn parse_all_configs(&self) -> Result<(), errors::Error> {
        io::webhooks_parse_all_configs(self)
    }

    pub fn wait_lock<'a>(&'a self) -> MutexGuard<'a, database::Session> {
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
}
