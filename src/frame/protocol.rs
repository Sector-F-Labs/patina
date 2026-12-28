//! Patina's own Wayland protocol, `protocols/patina-window-v1.xml`: where an
//! app's windows open.
#![allow(
    non_upper_case_globals,
    non_camel_case_types,
    unused,
    missing_docs,
    clippy::all
)]

use wayland_client;
use wayland_client::protocol::*;

pub mod __interfaces {
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("./protocols/patina-window-v1.xml");
}
use self::__interfaces::*;
wayland_scanner::generate_client_code!("./protocols/patina-window-v1.xml");
