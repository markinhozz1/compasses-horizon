//! Pure-Rust core logic shared by Nature's Compass and Explorer's Compass on Horizon.
//!
//! No game or WASM dependencies: all rules, search plans, filtering, sorting,
//! bearing math, and state encoding are host-testable via `cargo test`.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

/// Maximum potential biome samples Horizon allows in one synchronous search.
pub const MAX_BIOME_SAMPLES: u64 = 65_536;

/// Default maximum biome search radius (Nature's Compass default: 10,000 blocks).
pub const DEFAULT_BIOME_RADIUS: i32 = 10_000;

/// Default structure search radius in placement-cell rings (`/locate` default: 100).
pub const DEFAULT_STRUCTURE_RADIUS: i32 = 100;

/// Maximum target ID length accepted in custom data or commands.
pub const MAX_TARGET_LEN: usize = 128;

/// Maximum search query length inside the GUI text field.
pub const MAX_QUERY_LEN: usize = 48;

/// Which compass flavor is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompassKind {
    Biome,
    Structure,
}

impl CompassKind {
    pub const fn key_prefix(self) -> &'static str {
        match self {
            Self::Biome => "natures_compass",
            Self::Structure => "explorers_compass",
        }
    }

    pub const fn registry_name(self) -> &'static str {
        match self {
            Self::Biome => "minecraft:worldgen/biome",
            Self::Structure => "minecraft:worldgen/structure",
        }
    }
}

/// Lifecycle state stored on each individual compass item stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchStatus {
    #[default]
    NotSearched,
    Searching,
    Found,
    NotFound,
}

impl SearchStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotSearched => "not_searched",
            Self::Searching => "searching",
            Self::Found => "found",
            Self::NotFound => "not_found",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "searching" => Self::Searching,
            "found" => Self::Found,
            "not_found" => Self::NotFound,
            _ => Self::NotSearched,
        }
    }
}

/// Persisted state saved inside `minecraft:custom_data` on a compass item stack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompassState {
    pub status: SearchStatus,
    pub target: Option<String>,
    pub pos: Option<[i32; 3]>,
    pub dimension: Option<String>,
}

impl CompassState {
    pub fn reset() -> Self {
        Self::default()
    }

    pub fn found(target: String, pos: [i32; 3], dimension: String) -> Self {
        Self {
            status: SearchStatus::Found,
            target: Some(target),
            pos: Some(pos),
            dimension: Some(dimension),
        }
    }

    pub fn not_found(target: String, dimension: String) -> Self {
        Self {
            status: SearchStatus::NotFound,
            target: Some(target),
            pos: None,
            dimension: Some(dimension),
        }
    }

    pub fn matches_dimension(&self, current_dim: &str) -> bool {
        self.dimension
            .as_deref()
            .is_some_and(|dim| dim == current_dim)
    }
}

/// One validated pass for `LevelRef::find_closest_biome`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeSearchPlan {
    pub radius: i32,
    pub horizontal_step: i32,
    pub vertical_step: i32,
}

impl BiomeSearchPlan {
    /// Exact work bound documented on `BiomeSearch::new`.
    pub fn potential_samples(self, dim_height: i32) -> u64 {
        if self.radius < 0 || self.horizontal_step <= 0 || self.vertical_step <= 0 || dim_height <= 0
        {
            return u64::MAX;
        }
        let h_span = (self.radius / self.horizontal_step) as u64;
        let side = h_span.saturating_mul(2).saturating_add(1);
        let layers = ((dim_height - 1) / self.vertical_step) as u64 + 1;
        side.saturating_mul(side).saturating_mul(layers)
    }
}

/// Compute the smallest positive horizontal step that keeps `potential_samples <= MAX_BIOME_SAMPLES`.
pub fn safe_horizontal_step(radius: i32, dim_height: i32, vertical_step: i32, min_step: i32) -> i32 {
    let h = dim_height.max(1);
    let v = vertical_step.max(1);
    let r = radius.max(0);
    let layers = ((h - 1) / v) as u64 + 1;
    let max_side_sq = MAX_BIOME_SAMPLES / layers.max(1);
    let max_side = integer_sqrt(max_side_sq);
    let max_h_span = (max_side.saturating_sub(1)) / 2;
    if max_h_span == 0 {
        return r.saturating_add(1).max(min_step.max(1));
    }
    let min_allowed = ((r as u64) + max_h_span - 1) / max_h_span;
    (min_allowed as i32).max(min_step.max(1))
}

fn integer_sqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// Build an expanding multi-pass biome search plan (fine close pass first, then
/// medium, then long-range up to `max_radius`), guaranteed to never exceed
/// `MAX_BIOME_SAMPLES` for any dimension height.
pub fn plan_biome_search(max_radius: i32, dim_height: i32) -> Vec<BiomeSearchPlan> {
    let h = dim_height.max(1);
    let v_step = if h <= 128 { 32 } else { 64 };
    let target_r = max_radius.max(64);
    let stages: [(i32, i32); 3] = [
        (target_r.min(1_536), 32),
        (target_r.min(4_096), 64),
        (target_r, 128),
    ];

    let mut plans = Vec::with_capacity(3);
    for (radius, desired_step) in stages {
        if plans
            .last()
            .is_some_and(|prev: &BiomeSearchPlan| prev.radius == radius)
        {
            continue;
        }
        let step = safe_horizontal_step(radius, h, v_step, desired_step);
        let plan = BiomeSearchPlan {
            radius,
            horizontal_step: step,
            vertical_step: v_step,
        };
        if plan.potential_samples(h) <= MAX_BIOME_SAMPLES {
            plans.push(plan);
        }
    }
    plans
}

/// Sort order inside the compass search list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortMode {
    #[default]
    Name,
    Namespace,
}

impl SortMode {
    pub const fn toggle(self) -> Self {
        match self {
            Self::Name => Self::Namespace,
            Self::Namespace => Self::Name,
        }
    }

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Name => "compass.sort.name",
            Self::Namespace => "compass.sort.source",
        }
    }

    pub const fn fallback_label(self) -> &'static str {
        match self {
            Self::Name => "A-Z",
            Self::Namespace => "Mod",
        }
    }
}

/// Split a registry identifier like `"minecraft:cherry_grove"` into `("minecraft", "cherry_grove")`.
pub fn split_namespace(id: &str) -> (&str, &str) {
    match id.split_once(':') {
        Some((ns, path)) => (ns, path),
        None => ("minecraft", id),
    }
}

/// Format `"minecraft:cherry_grove"` as `"Cherry Grove"`.
pub fn format_entry_name(id: &str) -> String {
    let (_, path) = split_namespace(id);
    let mut out = String::with_capacity(path.len());
    for (i, word) in path.split(['_', '/', '-']).filter(|w| !w.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            for up in first.to_uppercase() {
                out.push(up);
            }
            out.push_str(chars.as_str());
        }
    }
    if out.is_empty() {
        id.to_string()
    } else {
        out
    }
}

/// Filter registry IDs by a case-insensitive substring query (matches raw ID or
/// formatted display name) and sort according to `mode`.
pub fn filter_and_sort(entries: &[String], query: &str, mode: SortMode) -> Vec<String> {
    let q = query.trim().to_ascii_lowercase();
    let mut out: Vec<String> = entries
        .iter()
        .filter(|id| {
            if q.is_empty() {
                return true;
            }
            id.to_ascii_lowercase().contains(&q)
                || format_entry_name(id).to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    out.sort_by(|a, b| match mode {
        SortMode::Name => {
            let na = format_entry_name(a);
            let nb = format_entry_name(b);
            na.cmp(&nb).then_with(|| a.cmp(b))
        }
        SortMode::Namespace => {
            let (nsa, pa) = split_namespace(a);
            let (nsb, pb) = split_namespace(b);
            nsa.cmp(nsb).then_with(|| pa.cmp(pb))
        }
    });
    out
}

/// Clamp a list scroll offset so the viewport stays within `total_items`.
pub fn clamp_scroll(scroll: usize, total_items: usize, visible_rows: usize) -> usize {
    let max_scroll = total_items.saturating_sub(visible_rows);
    scroll.min(max_scroll)
}

/// Rounded horizontal (XZ) distance in blocks.
pub fn horizontal_distance(from: [i32; 3], to: [i32; 3]) -> i32 {
    let dx = (to[0] - from[0]) as f64;
    let dz = (to[2] - from[2]) as f64;
    (dx * dx + dz * dz).sqrt().round() as i32
}

/// World-space cardinal direction from `from` to `to` (`-Z` = North, `+X` = East).
pub fn cardinal_direction(from: [f64; 3], to: [f64; 3]) -> &'static str {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    if dx * dx + dz * dz < 1.0 {
        return "•";
    }
    // 0° = East (+X), 90° = South (+Z), -90° = North (-Z), ±180° = West (-X)
    let angle = dz.atan2(dx).to_degrees();
    let idx = (((angle + 22.5 + 360.0) % 360.0) / 45.0) as usize;
    match idx {
        0 => "E",
        1 => "SE",
        2 => "S",
        3 => "SW",
        4 => "W",
        5 => "NW",
        6 => "N",
        7 => "NE",
        _ => "E",
    }
}

/// Relative compass angle in `0.0..1.0` where `0.0` is straight ahead of the player
/// (`player_yaw_deg` follows Minecraft convention: 0 = South +Z, 90 = West -X, -90 = East +X, 180 = North -Z).
pub fn relative_compass_angle(player_yaw_deg: f64, from: [f64; 3], to: [f64; 3]) -> f64 {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    // Target angle in Minecraft yaw space: atan2(-dx, dz)
    let target_yaw = (-dx).atan2(dz).to_degrees();
    let diff = (target_yaw - player_yaw_deg).rem_euclid(360.0);
    diff / 360.0
}

/// Quantized compass sprite frame index `0..=31` matching vanilla compass textures.
pub fn compass_frame_index(player_yaw_deg: f64, from: [f64; 3], to: [f64; 3]) -> u8 {
    let norm = relative_compass_angle(player_yaw_deg, from, to);
    ((norm * 32.0).round() as usize % 32) as u8
}

/// Relative screen arrow pointing from player's facing direction toward target.
pub fn relative_arrow(player_yaw_deg: f64, from: [f64; 3], to: [f64; 3]) -> &'static str {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    if dx * dx + dz * dz < 1.0 {
        return "●";
    }
    let norm = relative_compass_angle(player_yaw_deg, from, to);
    let idx = ((norm * 8.0).round() as usize) % 8;
    // In Minecraft yaw space, positive diff turns clockwise (right from player's view).
    match idx {
        0 => "↑",
        1 => "↗",
        2 => "→",
        3 => "↘",
        4 => "↓",
        5 => "↙",
        6 => "←",
        7 => "↖",
        _ => "↑",
    }
}

/// Validate and normalize a user-entered biome or structure identifier.
pub fn normalize_target_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > MAX_TARGET_LEN {
        return None;
    }
    if trimmed.contains(':') {
        Some(trimmed)
    } else {
        Some(format!("minecraft:{trimmed}"))
    }
}

/// Append a single printable character to a GUI search query within `MAX_QUERY_LEN`.
pub fn push_query_char(query: &mut String, ch: char) -> bool {
    if query.chars().count() >= MAX_QUERY_LEN {
        return false;
    }
    if ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '/' | '-' | ' ') {
        query.push(ch);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_search_plan_never_exceeds_sample_limit() {
        for dim_height in [128, 256, 384, 512, 1024] {
            let plans = plan_biome_search(DEFAULT_BIOME_RADIUS, dim_height);
            assert!(!plans.is_empty(), "expected non-empty plan for height {dim_height}");
            for plan in &plans {
                let samples = plan.potential_samples(dim_height);
                assert!(
                    samples <= MAX_BIOME_SAMPLES,
                    "plan {plan:?} for height {dim_height} exceeded cap: {samples}"
                );
            }
            assert_eq!(plans.last().map(|p| p.radius), Some(DEFAULT_BIOME_RADIUS));
        }
    }

    #[test]
    fn biome_search_plan_is_strictly_expanding() {
        let plans = plan_biome_search(10_000, 384);
        assert_eq!(plans.len(), 3);
        assert!(plans[0].radius < plans[1].radius);
        assert!(plans[1].radius < plans[2].radius);
        assert!(plans[0].horizontal_step <= plans[1].horizontal_step);
    }

    #[test]
    fn format_entry_name_handles_namespaces_and_paths() {
        assert_eq!(format_entry_name("minecraft:cherry_grove"), "Cherry Grove");
        assert_eq!(
            format_entry_name("minecraft:village_plains"),
            "Village Plains"
        );
        assert_eq!(
            format_entry_name("terralith:alpha_islands_winter"),
            "Alpha Islands Winter"
        );
        assert_eq!(format_entry_name("deep_dark"), "Deep Dark");
    }

    #[test]
    fn filter_and_sort_matches_display_and_raw_id() {
        let items = vec![
            "minecraft:plains".to_string(),
            "minecraft:cherry_grove".to_string(),
            "biomesoplenty:cherry_blossom_grove".to_string(),
            "minecraft:desert".to_string(),
        ];

        let filtered = filter_and_sort(&items, "cherry", SortMode::Name);
        assert_eq!(
            filtered,
            vec![
                "biomesoplenty:cherry_blossom_grove",
                "minecraft:cherry_grove"
            ]
        );

        let by_ns = filter_and_sort(&items, "", SortMode::Namespace);
        assert_eq!(by_ns[0], "biomesoplenty:cherry_blossom_grove");
        assert_eq!(by_ns[1], "minecraft:cherry_grove");
        assert_eq!(by_ns[2], "minecraft:desert");
        assert_eq!(by_ns[3], "minecraft:plains");
    }

    #[test]
    fn distance_and_direction_math_is_accurate() {
        assert_eq!(horizontal_distance([0, 64, 0], [3, 120, 4]), 5);
        assert_eq!(cardinal_direction([0.0, 64.0, 0.0], [0.0, 64.0, -50.0]), "N");
        assert_eq!(cardinal_direction([0.0, 64.0, 0.0], [50.0, 64.0, 0.0]), "E");
        assert_eq!(cardinal_direction([0.0, 64.0, 0.0], [0.0, 64.0, 50.0]), "S");
        assert_eq!(cardinal_direction([0.0, 64.0, 0.0], [-50.0, 64.0, 0.0]), "W");
        assert_eq!(cardinal_direction([0.0, 64.0, 0.0], [50.0, 64.0, -50.0]), "NE");

        // Facing South (yaw = 0): target straight South is ↑
        assert_eq!(relative_arrow(0.0, [0.0, 64.0, 0.0], [0.0, 64.0, 100.0]), "↑");
        // Facing South (yaw = 0): target straight North is ↓
        assert_eq!(relative_arrow(0.0, [0.0, 64.0, 0.0], [0.0, 64.0, -100.0]), "↓");
        // Facing South (yaw = 0): target straight West (-X) is to the player's right (→)
        assert_eq!(relative_arrow(0.0, [0.0, 64.0, 0.0], [-100.0, 64.0, 0.0]), "→");
        // Facing South (yaw = 0): target straight East (+X) is to the player's left (←)
        assert_eq!(relative_arrow(0.0, [0.0, 64.0, 0.0], [100.0, 64.0, 0.0]), "←");

        assert_eq!(compass_frame_index(0.0, [0.0, 64.0, 0.0], [0.0, 64.0, 100.0]), 0);
        assert_eq!(compass_frame_index(0.0, [0.0, 64.0, 0.0], [0.0, 64.0, -100.0]), 16);
    }

    #[test]
    fn normalize_target_id_adds_minecraft_namespace() {
        assert_eq!(
            normalize_target_id("  Cherry_Grove "),
            Some("minecraft:cherry_grove".to_string())
        );
        assert_eq!(
            normalize_target_id("terralith:mirage_isles"),
            Some("terralith:mirage_isles".to_string())
        );
        assert_eq!(normalize_target_id("   "), None);
    }

    #[test]
    fn status_round_trips() {
        for status in [
            SearchStatus::NotSearched,
            SearchStatus::Searching,
            SearchStatus::Found,
            SearchStatus::NotFound,
        ] {
            assert_eq!(SearchStatus::parse(status.as_str()), status);
        }
    }
}
