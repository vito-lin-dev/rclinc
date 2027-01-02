//! Our log goes to that of the system.

use std::{
    io::{self, Write},
    sync::Arc,
};

use rclinc_node::logging::LogSettings;

use crate::System;

/// The same as on a computer, and the app itself.
const RULES: &str = "warn,rclinc_mobile_lib=info,rclinc_node=info,rclinc_net=info,\
                     iroh::protocol=error";

/// Passes on everything that is logged from now on. Only the first time.
pub(crate) fn start(system: Arc<dyn System>) {
    let settings = LogSettings {
        rules: Some(RULES.to_owned()),
        ..LogSettings::default()
    };
    let writer = move || Lines(system.clone());
    let subscriber = settings.subscriber(writer, false, None);
    // There is one already if a test has started the app twice.
    let _ = tracing::subscriber::set_global_default(subscriber);
}

struct Lines(Arc<dyn System>);

impl Write for Lines {
    /// Gets one message at a time.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.log(String::from_utf8_lossy(bytes).trim_end());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
