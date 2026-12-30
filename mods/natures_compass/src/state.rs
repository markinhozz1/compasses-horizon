//! Shared client and server transient state (cleared on world close).

use crate::payloads::ServerMsg;
use compass_core::{CompassState, SortMode};
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub enum PendingAction {
    OpenGui { player: u128, hand_main: bool },
    Reset { player: u128, hand_main: bool },
    Search {
        player: u128,
        target: String,
        hand_main: bool,
    },
    Teleport { player: u128, hand_main: bool },
}

#[derive(Default)]
pub struct ClientUi {
    pub open_requested: bool,
    pub close_requested: bool,
    pub entries: Vec<String>,
    pub filtered: Vec<String>,
    pub query: String,
    pub sort_mode: SortMode,
    pub scroll: usize,
    pub selected: Option<String>,
    pub hand_main: bool,
    pub can_teleport: bool,
    pub dimension: String,
    pub state: CompassState,
    pub pending: VecDeque<ServerMsg>,
    pub hud_state: Option<CompassState>,
    pub notice: String,
}

#[derive(Default)]
pub struct ServerState {
    pub pending: VecDeque<PendingAction>,
}

static CLIENT: Mutex<Option<ClientUi>> = Mutex::new(None);
static SERVER: Mutex<Option<ServerState>> = Mutex::new(None);

pub fn with_client<R>(f: impl FnOnce(&mut ClientUi) -> R) -> R {
    let mut guard = CLIENT.lock().unwrap_or_else(|p| p.into_inner());
    let ui = guard.get_or_insert_with(ClientUi::default);
    f(ui)
}

pub fn with_server<R>(f: impl FnOnce(&mut ServerState) -> R) -> R {
    let mut guard = SERVER.lock().unwrap_or_else(|p| p.into_inner());
    let st = guard.get_or_insert_with(ServerState::default);
    f(st)
}

pub fn queue_server(action: PendingAction) {
    with_server(|s| s.pending.push_back(action));
}

pub fn clear_all() {
    let mut c = CLIENT.lock().unwrap_or_else(|p| p.into_inner());
    *c = None;
    let mut s = SERVER.lock().unwrap_or_else(|p| p.into_inner());
    *s = None;
}
