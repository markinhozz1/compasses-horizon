//! Typed client/server payloads for Explorer's Compass.

use crate::ids::{PAYLOAD_ACTION, PAYLOAD_OPEN, PAYLOAD_VERSION};
use mod_api::{PayloadCodec, PayloadId, ToClient, ToServer};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq, PayloadCodec)]
pub enum ClientMsg {
    Open {
        entries: Vec<String>,
        status: String,
        target: Option<String>,
        has_pos: bool,
        x: i32,
        y: i32,
        z: i32,
        dimension: String,
        can_teleport: bool,
        hand_main: bool,
    },
    SearchUpdate {
        status: String,
        target: Option<String>,
        has_pos: bool,
        x: i32,
        y: i32,
        z: i32,
        dimension: String,
    },
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq, PayloadCodec)]
pub enum ServerMsg {
    Search { target: String, hand_main: bool },
    Reset { hand_main: bool },
    Teleport { hand_main: bool },
    Close,
}

static TO_CLIENT: OnceLock<ToClient<ClientMsg>> = OnceLock::new();
static TO_SERVER: OnceLock<ToServer<ServerMsg>> = OnceLock::new();

pub fn to_client() -> Option<&'static ToClient<ClientMsg>> {
    TO_CLIENT.get()
}

pub fn to_server() -> Option<&'static ToServer<ServerMsg>> {
    TO_SERVER.get()
}

pub fn register(registrar: &mut dyn mod_api::Registrar) {
    let mut payloads = registrar.payload_handlers();
    let mut typed = payloads.registrar(PAYLOAD_VERSION);
    let client = typed.play_to_client_typed(
        PayloadId(PAYLOAD_OPEN.to_string()),
        crate::ui::on_client_msg,
    );
    let server = typed.play_to_server_typed(
        PayloadId(PAYLOAD_ACTION.to_string()),
        crate::game::on_server_msg,
    );
    let _ = TO_CLIENT.set(client);
    let _ = TO_SERVER.set(server);
}
