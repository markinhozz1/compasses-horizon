//! Emerald-accented Nature's Compass search GUI and top-left HUD overlay.

use crate::ids::{ITEM_ID, MOD_ID};
use crate::nbt::read_compass_state;
use crate::payloads::{ClientMsg, ServerMsg, to_server};
use crate::state::with_client;
use compass_core::{
    CompassState, SearchStatus, cardinal_direction, clamp_scroll, filter_and_sort,
    format_entry_name, horizontal_distance, push_query_char, relative_arrow, split_namespace,
};
use mod_api::{ClientHost, DrawContext, Flow, IPayloadContext, ScreenView, Text};

fn tr(host: &dyn ClientHost, key: &str, fallback: &str) -> String {
    match host.text_string(&Text::translate(key, Vec::new())) {
        Ok(s) if !s.is_empty() && s != key => s,
        _ => fallback.to_string(),
    }
}

const PANEL_W: f32 = 248.0;
const PANEL_H: f32 = 222.0;
const PAD: f32 = 10.0;
const ROW_H: f32 = 13.0;
const VISIBLE_ROWS: usize = 9;
const SEARCH_BOX_Y: f32 = 26.0;
const SEARCH_BOX_H: f32 = 16.0;
const SORT_BTN_W: f32 = 42.0;
const LIST_TOP: f32 = 48.0;
const LIST_H: f32 = ROW_H * VISIBLE_ROWS as f32;
const BTN_Y: f32 = 174.0;
const BTN_H: f32 = 16.0;

// Emerald palette for Nature's Compass
const ACCENT: u32 = 0xFF56C870;
const ACCENT_DIM: u32 = 0xFF285E38;
const PANEL_BG: u32 = 0xE6141B16;
const PANEL_BORDER: u32 = 0xFF4BA862;
const BOX_BG: u32 = 0xFF0C110E;
const ROW_ALT: u32 = 0x33203025;
const ROW_SEL: u32 = 0xAA2F6E42;
const ROW_HOVER: u32 = 0x552A5437;
const TEXT_MAIN: u32 = 0xFFEAF7EC;
const TEXT_MUTED: u32 = 0xFF8EAA95;
const TEXT_WARN: u32 = 0xFFF28B82;

pub fn on_client_msg(msg: ClientMsg, _cx: &mut dyn IPayloadContext) -> Result<(), String> {
    match msg {
        ClientMsg::Open {
            entries,
            status,
            target,
            has_pos,
            x,
            y,
            z,
            dimension,
            can_teleport,
            hand_main,
        } => {
            with_client(|ui| {
                ui.entries = entries;
                ui.query.clear();
                ui.scroll = 0;
                ui.selected = target.clone();
                ui.hand_main = hand_main;
                ui.can_teleport = can_teleport;
                ui.dimension = dimension.clone();
                ui.state = CompassState {
                    status: SearchStatus::parse(&status),
                    target,
                    pos: has_pos.then_some([x, y, z]),
                    dimension: Some(dimension),
                };
                ui.filtered = filter_and_sort(&ui.entries, &ui.query, ui.sort_mode);
                ui.notice.clear();
                ui.open_requested = true;
                ui.close_requested = false;
            });
        }
        ClientMsg::SearchUpdate {
            status,
            target,
            has_pos,
            x,
            y,
            z,
            dimension,
        } => {
            with_client(|ui| {
                let parsed = SearchStatus::parse(&status);
                ui.state = CompassState {
                    status: parsed,
                    target,
                    pos: has_pos.then_some([x, y, z]),
                    dimension: Some(dimension),
                };
                ui.notice = match parsed {
                    SearchStatus::Found => "Found!".to_string(),
                    SearchStatus::NotFound => "Not found within range.".to_string(),
                    SearchStatus::Searching => "Searching...".to_string(),
                    SearchStatus::NotSearched => "Compass reset.".to_string(),
                };
            });
        }
        ClientMsg::Close => {
            with_client(|ui| {
                ui.close_requested = true;
                ui.open_requested = false;
            });
        }
    }
    Ok(())
}

pub fn client_tick(host: &mut dyn ClientHost) {
    let (open, close) = with_client(|ui| (ui.open_requested, ui.close_requested));
    if close {
        host.mod_screen_close(MOD_ID);
        with_client(|ui| ui.close_requested = false);
    }
    if open && host.mod_screen_open(MOD_ID) {
        with_client(|ui| ui.open_requested = false);
    }

    // Update live HUD snapshot from held item stack
    let held = host.local_player().and_then(|p| {
        let selected = p.selected_slot(host)? as u32;
        let slots = p.inventory_slots(host)?;
        let main = slots
            .iter()
            .find(|(idx, s)| *idx == selected && s.item().id(host) == ITEM_ID)
            .map(|(_, s)| s);
        let off = slots
            .iter()
            .find(|(idx, s)| *idx == 40 && s.item().id(host) == ITEM_ID)
            .map(|(_, s)| s);
        main.or(off).map(read_compass_state)
    });
    with_client(|ui| ui.hud_state = held);
}

pub fn flush_client_actions(host: &mut dyn ClientHost) {
    let msgs: Vec<ServerMsg> = with_client(|ui| ui.pending.drain(..).collect());
    if let Some(sender) = to_server() {
        for msg in msgs {
            let _ = sender.send(host, &msg);
        }
    }
}

fn origin(draw_size: [f32; 2]) -> [f32; 2] {
    [
        ((draw_size[0] - PANEL_W) * 0.5).max(4.0),
        ((draw_size[1] - PANEL_H) * 0.5).max(4.0),
    ]
}

fn inside(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

fn fit(draw: &dyn DrawContext, text: &str, max_w: f32) -> String {
    if draw.text_width(text) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        out.push(ch);
        if draw.text_width(&out) + 8.0 > max_w {
            out.pop();
            out.push_str("..");
            break;
        }
    }
    out
}

pub fn render_screen(host: &dyn ClientHost, draw: &mut dyn DrawContext, screen: &ScreenView) {
    if host.mod_screen() != Some(MOD_ID) {
        return;
    }
    let [ox, oy] = origin(draw.size());
    let [mx, my] = screen.mouse;

    // Dim backdrop & main panel
    draw.fill([0.0, 0.0, draw.size()[0], draw.size()[1]], 0x66000000);
    draw.fill([ox, oy, PANEL_W, PANEL_H], PANEL_BG);
    draw.fill([ox, oy, PANEL_W, 1.0], PANEL_BORDER);
    draw.fill([ox, oy + PANEL_H - 1.0, PANEL_W, 1.0], PANEL_BORDER);
    draw.fill([ox, oy, 1.0, PANEL_H], PANEL_BORDER);
    draw.fill([ox + PANEL_W - 1.0, oy, 1.0, PANEL_H], PANEL_BORDER);
    draw.fill([ox, oy, PANEL_W, 2.0], ACCENT);

    let title_s = tr(host, "gui.natures_compass.title", "Nature's Compass - Biomes");
    let hint_s = tr(host, "gui.natures_compass.filter_hint", "Type to filter biomes...");
    let search_s = tr(host, "gui.natures_compass.search", "Search");
    let reset_s = tr(host, "gui.natures_compass.reset", "Reset");
    let teleport_s = tr(host, "gui.natures_compass.teleport", "Teleport");
    let close_s = tr(host, "gui.natures_compass.close", "Close");
    let select_hint_s = tr(host, "gui.natures_compass.select_hint", "Select a biome and click Search.");
    let found_lbl_s = tr(host, "gui.natures_compass.found", "Found!");
    let not_found_lbl_s = tr(host, "gui.natures_compass.not_found_range", "Not found within range.");
    let searching_s = tr(host, "gui.natures_compass.searching", "Searching...");
    let reset_done_s = tr(host, "gui.natures_compass.reset_done", "Compass reset.");

    with_client(|ui| {
        draw.text(&title_s, [ox + PAD, oy + 9.0], ACCENT, true);
        let count_text = format!("{}", ui.filtered.len());
        let cw = draw.text_width(&count_text);
        draw.text(
            &count_text,
            [ox + PANEL_W - PAD - cw, oy + 9.0],
            TEXT_MUTED,
            true,
        );

        // Search input box + sort button
        let box_w = PANEL_W - PAD * 2.0 - SORT_BTN_W - 4.0;
        draw.fill([ox + PAD, oy + SEARCH_BOX_Y, box_w, SEARCH_BOX_H], BOX_BG);
        draw.fill([ox + PAD, oy + SEARCH_BOX_Y, box_w, 1.0], ACCENT_DIM);
        let display_q = if ui.query.is_empty() {
            hint_s.as_str()
        } else {
            &ui.query
        };
        let q_color = if ui.query.is_empty() {
            TEXT_MUTED
        } else {
            TEXT_MAIN
        };
        draw.text(
            &fit(draw, display_q, box_w - 8.0),
            [ox + PAD + 4.0, oy + SEARCH_BOX_Y + 4.0],
            q_color,
            true,
        );

        let sx = ox + PAD + box_w + 4.0;
        let sort_hover = inside(mx, my, sx, oy + SEARCH_BOX_Y, SORT_BTN_W, SEARCH_BOX_H);
        draw.fill(
            [sx, oy + SEARCH_BOX_Y, SORT_BTN_W, SEARCH_BOX_H],
            if sort_hover { ROW_SEL } else { ACCENT_DIM },
        );
        let sort_lbl = ui.sort_mode.fallback_label();
        let slw = draw.text_width(sort_lbl);
        draw.text(
            sort_lbl,
            [sx + (SORT_BTN_W - slw) * 0.5, oy + SEARCH_BOX_Y + 4.0],
            TEXT_MAIN,
            true,
        );

        // Scrollable biome list
        let list_w = PANEL_W - PAD * 2.0;
        draw.fill([ox + PAD, oy + LIST_TOP, list_w, LIST_H], BOX_BG);
        for row in 0..VISIBLE_ROWS {
            let idx = ui.scroll + row;
            let ry = oy + LIST_TOP + row as f32 * ROW_H;
            let Some(entry) = ui.filtered.get(idx) else {
                break;
            };
            let is_sel = ui.selected.as_deref() == Some(entry.as_str());
            let is_hover = inside(mx, my, ox + PAD, ry, list_w, ROW_H);
            if is_sel {
                draw.fill([ox + PAD, ry, list_w, ROW_H], ROW_SEL);
            } else if is_hover {
                draw.fill([ox + PAD, ry, list_w, ROW_H], ROW_HOVER);
            } else if row % 2 == 1 {
                draw.fill([ox + PAD, ry, list_w, ROW_H], ROW_ALT);
            }

            let name = format_entry_name(entry);
            let (ns, _) = split_namespace(entry);
            draw.text(
                &fit(draw, &name, list_w - 64.0),
                [ox + PAD + 4.0, ry + 3.0],
                TEXT_MAIN,
                true,
            );
            let ns_w = draw.text_width(ns);
            draw.text(
                &fit(draw, ns, 56.0),
                [ox + PAD + list_w - 4.0 - ns_w.min(56.0), ry + 3.0],
                TEXT_MUTED,
                false,
            );
        }

        // Action buttons
        let gap = 4.0;
        let btn_count = if ui.can_teleport { 4 } else { 3 };
        let bw = (list_w - gap * (btn_count - 1) as f32) / btn_count as f32;
        let mut bx = ox + PAD;

        let draw_btn = |draw: &mut dyn DrawContext, x: f32, label: &str, enabled: bool| {
            let hover = enabled && inside(mx, my, x, oy + BTN_Y, bw, BTN_H);
            let bg = if !enabled {
                0xFF222824
            } else if hover {
                ACCENT
            } else {
                ACCENT_DIM
            };
            draw.fill([x, oy + BTN_Y, bw, BTN_H], bg);
            let lw = draw.text_width(label);
            draw.text(
                label,
                [x + (bw - lw) * 0.5, oy + BTN_Y + 4.0],
                if enabled { TEXT_MAIN } else { TEXT_MUTED },
                true,
            );
        };

        draw_btn(draw, bx, &search_s, ui.selected.is_some());
        bx += bw + gap;
        draw_btn(draw, bx, &reset_s, true);
        bx += bw + gap;
        if ui.can_teleport {
            draw_btn(
                draw,
                bx,
                &teleport_s,
                ui.state.status == SearchStatus::Found && ui.state.pos.is_some(),
            );
            bx += bw + gap;
        }
        draw_btn(draw, bx, &close_s, true);

        // Status footer
        let status_text = if !ui.notice.is_empty() {
            match ui.state.status {
                SearchStatus::Found => found_lbl_s.clone(),
                SearchStatus::NotFound => not_found_lbl_s.clone(),
                SearchStatus::Searching => searching_s.clone(),
                SearchStatus::NotSearched => reset_done_s.clone(),
            }
        } else {
            match (&ui.state.status, &ui.state.target, ui.state.pos) {
                (SearchStatus::Found, Some(t), Some([x, y, z])) => {
                    format!("{} @ {x}, {y}, {z}", format_entry_name(t))
                }
                (SearchStatus::NotFound, Some(t), _) => {
                    format!("{}: {}", not_found_lbl_s, format_entry_name(t))
                }
                _ => select_hint_s.clone(),
            }
        };
        let sc = if ui.state.status == SearchStatus::NotFound {
            TEXT_WARN
        } else {
            TEXT_MUTED
        };
        draw.text(
            &fit(draw, &status_text, list_w),
            [ox + PAD, oy + 198.0],
            sc,
            true,
        );
    });
}

pub fn click(host: &dyn ClientHost, screen: &ScreenView, button: i32) -> Flow {
    if host.mod_screen() != Some(MOD_ID) || button != 0 {
        return Flow::Continue;
    }
    let [ox, oy] = origin([screen.rect[2], screen.rect[3]]);
    let [mx, my] = screen.mouse;
    let list_w = PANEL_W - PAD * 2.0;
    let box_w = list_w - SORT_BTN_W - 4.0;

    with_client(|ui| {
        let sx = ox + PAD + box_w + 4.0;
        if inside(mx, my, sx, oy + SEARCH_BOX_Y, SORT_BTN_W, SEARCH_BOX_H) {
            ui.sort_mode = ui.sort_mode.toggle();
            ui.filtered = filter_and_sort(&ui.entries, &ui.query, ui.sort_mode);
            ui.scroll = clamp_scroll(ui.scroll, ui.filtered.len(), VISIBLE_ROWS);
            return Flow::Cancel;
        }

        if inside(mx, my, ox + PAD, oy + LIST_TOP, list_w, LIST_H) {
            let row = ((my - (oy + LIST_TOP)) / ROW_H).floor() as usize;
            if let Some(entry) = ui.filtered.get(ui.scroll + row) {
                ui.selected = Some(entry.clone());
            }
            return Flow::Cancel;
        }

        let gap = 4.0;
        let btn_count = if ui.can_teleport { 4 } else { 3 };
        let bw = (list_w - gap * (btn_count - 1) as f32) / btn_count as f32;
        let mut bx = ox + PAD;

        if inside(mx, my, bx, oy + BTN_Y, bw, BTN_H) {
            if let Some(target) = ui.selected.clone() {
                ui.state.status = SearchStatus::Searching;
                ui.notice = "Searching...".to_string();
                ui.pending.push_back(ServerMsg::Search {
                    target,
                    hand_main: ui.hand_main,
                });
            }
            return Flow::Cancel;
        }
        bx += bw + gap;
        if inside(mx, my, bx, oy + BTN_Y, bw, BTN_H) {
            ui.pending.push_back(ServerMsg::Reset {
                hand_main: ui.hand_main,
            });
            return Flow::Cancel;
        }
        bx += bw + gap;
        if ui.can_teleport {
            if inside(mx, my, bx, oy + BTN_Y, bw, BTN_H)
                && ui.state.status == SearchStatus::Found
                && ui.state.pos.is_some()
            {
                ui.pending.push_back(ServerMsg::Teleport {
                    hand_main: ui.hand_main,
                });
            }
            bx += bw + gap;
        }
        if inside(mx, my, bx, oy + BTN_Y, bw, BTN_H) {
            ui.close_requested = true;
            return Flow::Cancel;
        }

        Flow::Cancel
    })
}

pub fn scroll(host: &dyn ClientHost, delta_y: f64) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    with_client(|ui| {
        if delta_y > 0.0 {
            ui.scroll = ui.scroll.saturating_sub(2);
        } else if delta_y < 0.0 {
            ui.scroll = clamp_scroll(ui.scroll + 2, ui.filtered.len(), VISIBLE_ROWS);
        }
    });
    Flow::Cancel
}

pub fn key(host: &dyn ClientHost, key_name: &str) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    match key_name {
        "key.keyboard.escape" => {
            with_client(|ui| ui.close_requested = true);
            Flow::Cancel
        }
        "key.keyboard.backspace" => {
            with_client(|ui| {
                ui.query.pop();
                ui.filtered = filter_and_sort(&ui.entries, &ui.query, ui.sort_mode);
                ui.scroll = 0;
            });
            Flow::Cancel
        }
        "key.keyboard.enter" | "key.keyboard.kp.enter" => {
            with_client(|ui| {
                if let Some(target) = ui.selected.clone() {
                    ui.state.status = SearchStatus::Searching;
                    ui.notice = "Searching...".to_string();
                    ui.pending.push_back(ServerMsg::Search {
                        target,
                        hand_main: ui.hand_main,
                    });
                }
            });
            Flow::Cancel
        }
        _ => Flow::Cancel,
    }
}

pub fn char_typed(host: &dyn ClientHost, ch: char) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    with_client(|ui| {
        if push_query_char(&mut ui.query, ch) {
            ui.filtered = filter_and_sort(&ui.entries, &ui.query, ui.sort_mode);
            ui.scroll = 0;
        }
    });
    Flow::Cancel
}

pub fn render_hud(host: &dyn ClientHost, draw: &mut dyn DrawContext) {
    if host.mod_screen().is_some() {
        return;
    }
    let Some(state) = with_client(|ui| ui.hud_state.clone()) else {
        return;
    };
    let cam = host.camera();

    let mut lines: Vec<(String, u32)> = Vec::with_capacity(4);
    match (&state.status, &state.target, state.pos) {
        (SearchStatus::Found, Some(target), Some([x, y, z])) => {
            lines.push((format_entry_name(target), ACCENT));
            if let Some(c) = cam.as_ref() {
                if state.matches_dimension(&c.dimension) {
                    let from_i = [c.position[0] as i32, c.position[1] as i32, c.position[2] as i32];
                    let dist = horizontal_distance(from_i, [x, y, z]);
                    let to_f = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
                    let arrow = relative_arrow(c.yaw as f64, c.position, to_f);
                    let card = cardinal_direction(c.position, to_f);
                    lines.push((format!("{arrow} {dist} m ({card})"), TEXT_MAIN));
                    lines.push((format!("X: {x}  Y: {y}  Z: {z}"), TEXT_MUTED));
                } else {
                    lines.push((tr(host, "gui.natures_compass.other_dim", "Other dimension"), TEXT_MUTED));
                }
            } else {
                lines.push((format!("X: {x}  Y: {y}  Z: {z}"), TEXT_MUTED));
            }
        }
        (SearchStatus::NotFound, Some(target), _) => {
            lines.push((format_entry_name(target), TEXT_WARN));
            lines.push((tr(host, "gui.natures_compass.not_found", "Not found"), TEXT_MUTED));
        }
        _ => {
            lines.push((tr(host, "item.natures_compass.natures_compass", "Nature's Compass"), ACCENT));
            lines.push((tr(host, "gui.natures_compass.right_click_hint", "Right-click to search"), TEXT_MUTED));
        }
    }

    let max_w = lines
        .iter()
        .map(|(t, _)| draw.text_width(t))
        .fold(96.0_f32, f32::max);
    let box_w = max_w + 12.0;
    let box_h = lines.len() as f32 * 11.0 + 8.0;
    let x = 6.0;
    let y = 6.0;

    draw.fill([x, y, box_w, box_h], 0xB8111813);
    draw.fill([x, y, 2.0, box_h], ACCENT);
    for (i, (text, color)) in lines.iter().enumerate() {
        draw.text(text, [x + 6.0, y + 4.0 + i as f32 * 11.0], *color, true);
    }
}
