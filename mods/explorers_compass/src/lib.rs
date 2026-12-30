//! Explorer's Compass for Horizon: locate any vanilla or modded structure.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod game;
mod ids;
mod nbt;
mod payloads;
mod state;
mod ui;

use ids::{ITEM_ID, LAYER_ID};
use mod_api::{
    ClientHost, ClientTickPostEvent, Flow, GuiLayer, GuiLayerDrawEvent, GuiLayerPlacement, Hand,
    Hooks, HostSide, InteractionResult, ItemPart, RegisterCommandsEvent, RegisterGuiLayersEvent,
    Registrar, RegistrationContext, RunModCommandEvent, ScreenCharTypedPreEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderPostEvent, ServerHost, ServerTickEvent, ServerTickPhase, UseItemEvent,
    WorldLifecycleEvent, WorldPhase,
};
use state::{PendingAction, queue_server};

struct ExplorersCompassItem;

#[mod_api::horizon_part]
impl ItemPart for ExplorersCompassItem {
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let hand_main = matches!(event.hand, Hand::Main);
        match host {
            HostSide::Client(_) => Some(InteractionResult::Success),
            HostSide::Server(server) => {
                let uuid = event.player;
                let sneaking = server
                    .player(uuid)
                    .and_then(|p| p.entity().is_crouching(server))
                    .unwrap_or(false);
                if sneaking {
                    queue_server(PendingAction::Reset {
                        player: uuid,
                        hand_main,
                    });
                } else {
                    queue_server(PendingAction::OpenGui {
                        player: uuid,
                        hand_main,
                    });
                }
                Some(InteractionResult::SuccessServer)
            }
        }
    }
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let item = r.item_key(ITEM_ID);
        r.item_part(item, ExplorersCompassItem);
        payloads::register(r);
    }

    fn register_gui_layers(
        &self,
        _cx: &RegistrationContext,
        event: &mut RegisterGuiLayersEvent<'_>,
    ) {
        event.layers.push(GuiLayer {
            id: LAYER_ID.to_string(),
            placement: GuiLayerPlacement::AboveAll,
        });
    }

    fn gui_layer_draw(&self, host: &dyn ClientHost, event: &mut GuiLayerDrawEvent<'_>) {
        if event.layer == LAYER_ID {
            ui::render_hud(host, event.draw);
        }
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        game::register_commands(event);
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        game::run_command(host, event)
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickEnd { world_running } = event.phase
            && world_running
        {
            game::process_pending(host);
        }
    }

    fn world_lifecycle(&self, _host: &mut dyn ServerHost, event: &mut WorldLifecycleEvent<'_>) {
        if matches!(
            event.phase,
            WorldPhase::WorldCloseFinal | WorldPhase::WorldCloseFailed
        ) {
            state::clear_all();
        }
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        ui::flush_client_actions(host);
        ui::client_tick(host);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        ui::render_screen(host, event.draw, event.screen);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        ui::click(host, event.screen, event.button)
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        ui::scroll(host, event.scroll[1])
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        ui::key(host, event.key)
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        ui::char_typed(host, event.c)
    }
}
