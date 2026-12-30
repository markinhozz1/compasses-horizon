//! Server-side biome search, compass stack updates, teleport, and `/nc` commands.

use crate::ids::ITEM_ID;
use crate::nbt::{apply_compass_state, read_compass_state};
use crate::payloads::{ClientMsg, ServerMsg, to_client};
use crate::state::{PendingAction, queue_server, with_server};
use compass_core::{
    CompassKind, CompassState, DEFAULT_BIOME_RADIUS, SearchStatus, format_entry_name,
    normalize_target_id, plan_biome_search,
};
use mod_api::{
    BiomeSearch, Command, CommandArgumentValue, Flow, Hand, HostTransaction, IPayloadContext,
    ItemPlace, ItemStack, LevelRef, PlayerRef, RegisterCommandsEvent, RunModCommandEvent,
    ServerHost, Text,
};

pub fn on_server_msg(msg: ServerMsg, cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let Ok(player) = cx.player() else {
        return Ok(());
    };
    let uuid = player.uuid();
    match msg {
        ServerMsg::Search { target, hand_main } => {
            queue_server(PendingAction::Search {
                player: uuid,
                target,
                hand_main,
            });
        }
        ServerMsg::Reset { hand_main } => {
            queue_server(PendingAction::Reset {
                player: uuid,
                hand_main,
            });
        }
        ServerMsg::Teleport { hand_main } => {
            queue_server(PendingAction::Teleport {
                player: uuid,
                hand_main,
            });
        }
        ServerMsg::Close => {}
    }
    Ok(())
}

pub fn process_pending(host: &mut dyn ServerHost) {
    let actions: Vec<PendingAction> = with_server(|s| s.pending.drain(..).collect());
    for action in actions {
        match action {
            PendingAction::OpenGui { player, hand_main } => {
                open_gui(host, player, hand_main);
            }
            PendingAction::Reset { player, hand_main } => {
                reset_compass(host, player, hand_main);
            }
            PendingAction::Search {
                player,
                target,
                hand_main,
            } => {
                search_biome(host, player, hand_main, &target);
            }
            PendingAction::Teleport { player, hand_main } => {
                teleport_to_target(host, player, hand_main);
            }
        }
    }
}

fn hand_enum(hand_main: bool) -> Hand {
    if hand_main { Hand::Main } else { Hand::Off }
}

fn resolve_player(host: &dyn ServerHost, id: u128) -> Option<PlayerRef> {
    host.player(id)
}

fn held_compass_stack(
    host: &dyn ServerHost,
    player: PlayerRef,
    hand_main: bool,
) -> Option<ItemStack> {
    let slot = if hand_main {
        player.selected_slot(host)? as u32
    } else {
        40
    };
    let slots = player.inventory_slots(host)?;
    slots
        .into_iter()
        .find(|(idx, stack)| *idx == slot && stack.item().id(host) == ITEM_ID)
        .map(|(_, stack)| stack)
}

fn write_compass_state(
    host: &mut dyn ServerHost,
    player_id: u128,
    hand_main: bool,
    state: &CompassState,
) -> bool {
    let place = ItemPlace::PlayerHand {
        player: player_id,
        hand: hand_enum(hand_main),
    };
    let Some(current) = place.stack(host) else {
        return false;
    };
    if current.item().id(host) != ITEM_ID {
        return false;
    }
    let state_clone = state.clone();
    host.transaction(|host, tx| {
        place.edit(host, tx, |stack| {
            apply_compass_state(stack, &state_clone);
        });
        Ok::<(), ()>(())
    })
    .is_ok()
}

fn can_player_teleport(host: &dyn ServerHost, player: PlayerRef) -> bool {
    player.has_infinite_materials(host) == Some(true)
        || player.permission_level(host).unwrap_or(0) >= 2
}

fn player_level_and_dim(host: &dyn ServerHost, player: PlayerRef) -> Option<(LevelRef, String)> {
    let dim = player
        .dimension(host)
        .map(|d| d.to_string())
        .unwrap_or_else(|| host.dimension().to_string());
    let level = host.level(&dim).or_else(|| host.level(host.dimension()))?;
    Some((level, dim))
}

fn open_gui(host: &mut dyn ServerHost, player_id: u128, hand_main: bool) {
    let Some(player) = resolve_player(host, player_id) else {
        return;
    };
    let Some(stack) = held_compass_stack(host, player, hand_main) else {
        return;
    };
    let state = read_compass_state(&stack);
    let dim = player
        .dimension(host)
        .map(|d| d.to_string())
        .unwrap_or_else(|| host.dimension().to_string());

    let mut entries: Vec<String> = host
        .registry_entries(CompassKind::Biome.registry_name())
        .unwrap_or_default()
        .into_iter()
        .map(|id| id.to_string())
        .collect();
    entries.sort();

    let can_teleport = can_player_teleport(host, player);
    let (has_pos, x, y, z) = match state.pos {
        Some([x, y, z]) => (true, x, y, z),
        None => (false, 0, 0, 0),
    };
    if let Some(sender) = to_client() {
        let _ = sender.send(
            host,
            player,
            &ClientMsg::Open {
                entries,
                status: state.status.as_str().to_string(),
                target: state.target,
                has_pos,
                x,
                y,
                z,
                dimension: dim,
                can_teleport,
                hand_main,
            },
        );
    }
}

fn reset_compass(host: &mut dyn ServerHost, player_id: u128, hand_main: bool) {
    let state = CompassState::reset();
    let _ = write_compass_state(host, player_id, hand_main, &state);
    if let Some(player) = resolve_player(host, player_id) {
        let dim = player
            .dimension(host)
            .map(|d| d.to_string())
            .unwrap_or_else(|| host.dimension().to_string());
        if let Some(sender) = to_client() {
            let _ = sender.send(
                host,
                player,
                &ClientMsg::SearchUpdate {
                    status: state.status.as_str().to_string(),
                    target: None,
                    has_pos: false,
                    x: 0,
                    y: 0,
                    z: 0,
                    dimension: dim,
                },
            );
        }
    }
}

fn search_biome(host: &mut dyn ServerHost, player_id: u128, hand_main: bool, raw_target: &str) {
    let Some(target) = normalize_target_id(raw_target) else {
        return;
    };
    let Some(player) = resolve_player(host, player_id) else {
        return;
    };
    let Some(pos_f) = player.entity().position(host) else {
        return;
    };
    let origin = [
        pos_f[0].floor() as i32,
        pos_f[1].floor() as i32,
        pos_f[2].floor() as i32,
    ];
    let Some((level, dim)) = player_level_and_dim(host, player) else {
        return;
    };
    let dim_height = level.dimension_shape(host).map(|s| s.height).unwrap_or(384);

    let plans = plan_biome_search(DEFAULT_BIOME_RADIUS, dim_height);
    let mut found = None;
    for plan in plans {
        let params = BiomeSearch::new(
            origin,
            plan.radius,
            plan.horizontal_step,
            plan.vertical_step,
        );
        if let Some(res) = level.find_closest_biome(host, &target, params) {
            found = Some(res);
            break;
        }
    }

    let new_state = match found {
        Some(res) => CompassState::found(res.biome, res.position, dim.clone()),
        None => CompassState::not_found(target.clone(), dim.clone()),
    };

    let _ = write_compass_state(host, player_id, hand_main, &new_state);

    let (has_pos, x, y, z) = match new_state.pos {
        Some([x, y, z]) => (true, x, y, z),
        None => (false, 0, 0, 0),
    };
    if let Some(sender) = to_client() {
        let _ = sender.send(
            host,
            player,
            &ClientMsg::SearchUpdate {
                status: new_state.status.as_str().to_string(),
                target: new_state.target.clone(),
                has_pos,
                x,
                y,
                z,
                dimension: dim,
            },
        );
    }

    let label = format_entry_name(&target);
    match new_state.status {
        SearchStatus::Found => {
            if let Some([x, y, z]) = new_state.pos {
                let _ = player.tell(
                    host,
                    Text::literal(format!("Nature's Compass: Found {label} at {x}, {y}, {z}")),
                );
            }
        }
        _ => {
            let _ = player.tell(
                host,
                Text::literal(format!(
                    "Nature's Compass: {label} not found within 10,000 blocks"
                )),
            );
        }
    }
}

fn teleport_to_target(host: &mut dyn ServerHost, player_id: u128, hand_main: bool) {
    let Some(player) = resolve_player(host, player_id) else {
        return;
    };
    if !can_player_teleport(host, player) {
        return;
    }
    let Some(stack) = held_compass_stack(host, player, hand_main) else {
        return;
    };
    let state = read_compass_state(&stack);
    let Some([x, y, z]) = state.pos else {
        return;
    };
    let dest = [x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5];
    let _ = player.entity().teleport_to(host, dest, None);
    if let Some(sender) = to_client() {
        let _ = sender.send(host, player, &ClientMsg::Close);
    }
}

pub fn register_commands(event: &mut RegisterCommandsEvent<'_>) {
    event.commands.push(Command::new("nc search <biome:word>"));
    event.commands.push(Command::new("nc reset"));
    event.commands.push(Command::new("nc status"));
}

pub fn run_command(host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
    let lits = &event.command.literals;
    if lits.first().map(String::as_str) != Some("nc") {
        return Flow::Continue;
    }
    let Some(player) = host.players().acting_player() else {
        let _ = host.commands()
            .feedback(Text::literal("Run /nc as a player."));
        return Flow::Cancel;
    };
    let hand_main = held_compass_stack(host, player, true).is_some()
        || held_compass_stack(host, player, false).is_none();

    match lits.get(1).map(String::as_str) {
        Some("search") => {
            let Some(CommandArgumentValue::String(biome)) = event.command.argument("biome") else {
                let _ = host.commands()
                    .feedback(Text::literal("Usage: /nc search <biome>"));
                return Flow::Cancel;
            };
            let biome = biome.clone();
            search_biome(host, player.uuid(), hand_main, &biome);
            Flow::Cancel
        }
        Some("reset") => {
            reset_compass(host, player.uuid(), hand_main);
            let _ = host.commands()
                .feedback(Text::literal("Nature's Compass reset."));
            Flow::Cancel
        }
        Some("status") => {
            match held_compass_stack(host, player, hand_main) {
                Some(stack) => {
                    let st = read_compass_state(&stack);
                    let target = st
                        .target
                        .as_deref()
                        .map(format_entry_name)
                        .unwrap_or_else(|| "None".to_string());
                    let pos = st
                        .pos
                        .map(|[x, y, z]| format!("{x}, {y}, {z}"))
                        .unwrap_or_else(|| "-".to_string());
                    let _ = host.commands().feedback(Text::literal(format!(
                        "Nature's Compass: {} | target={target} | pos={pos}",
                        st.status.as_str()
                    )));
                }
                None => {
                    let _ = host.commands()
                        .feedback(Text::literal("Hold a Nature's Compass to inspect its state."));
                }
            }
            Flow::Cancel
        }
        _ => {
            let _ = host.commands()
                .feedback(Text::literal("Usage: /nc search <biome> | reset | status"));
            Flow::Cancel
        }
    }
}
