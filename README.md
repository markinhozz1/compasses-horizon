# Horizon Compasses — Nature's Compass & Explorer's Compass

Native-feel Rust/WASM ports of **Nature's Compass** (`natures_compass`) and **Explorer's Compass** (`explorers_compass`) for **Horizon** (Minecraft 26.3, `api = "0.2"`).

## Packages

- **`natures_compass.hmod`** — Locate any vanilla or modded biome in your current dimension (multi-pass search up to 10,000 blocks respecting `BiomeSearch::MAX_SAMPLES`).
  - Recipe: Saplings in corners (`#minecraft:saplings`), Logs on edges (`#minecraft:logs`), Compass in center (`minecraft:compass`).
  - Commands: `/nc search <biome>`, `/nc reset`, `/nc status`.
- **`explorers_compass.hmod`** — Locate any vanilla or modded structure in your current dimension (`StructureSearch::MAX_RADIUS = 100` placement-cell rings).
  - Recipe: Cobwebs in corners (`minecraft:cobweb`), Cracked Stone Bricks on edges (`minecraft:cracked_stone_bricks`), Compass in center (`minecraft:compass`).
  - Commands: `/ec search <structure>`, `/ec reset`, `/ec status`.

## Controls

- **Right-click** while holding a compass: Open the live search GUI (text filter, sort toggle `A-Z`/`Mod`, scroll wheel, Search, Reset, Teleport in Creative/Op, Close).
- **Shift + Right-click**: Reset the compass immediately.
- **Holding either compass**: Displays a clean top-left HUD overlay with target name, status, coordinates, horizontal distance, cardinal direction, and live directional arrow.
- **Item needle**: Backed by `minecraft:lodestone_tracker` with 32 custom directional frames (`00..31`) so the compass spins toward the found biome or structure right in your hand and hotbar.

## Development

```powershell
# Run pure-Rust core parity tests
cargo test --workspace

# Regenerate textures, icons, and JSON assets/data
python scripts/generate_assets.py
python scripts/generate_data.py
```
