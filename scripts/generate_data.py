"""Generate Horizon assets/ and data/ JSON files for Nature's Compass and Explorer's Compass."""

from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def write_json(path: Path, data: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def generate_item_models(mod_id: str) -> None:
    mod_dir = ROOT / "mods" / mod_id
    models_dir = mod_dir / "assets" / mod_id / "models" / "item"

    # Base model
    write_json(
        models_dir / f"{mod_id}.json",
        {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"{mod_id}:item/{mod_id}"},
        },
    )

    # 32 directional frame models
    for i in range(32):
        write_json(
            models_dir / f"{mod_id}_{i:02d}.json",
            {
                "parent": "minecraft:item/generated",
                "textures": {"layer0": f"{mod_id}:item/{mod_id}_{i:02d}"},
            },
        )

    # Conditional range_dispatch item definition pointing at lodestone tracker target
    entries = []
    # Vanilla compass range_dispatch thresholds (0.0..1.0)
    entries.append(
        {
            "threshold": 0.0,
            "model": {"type": "minecraft:model", "model": f"{mod_id}:item/{mod_id}_16"},
        }
    )
    for i in range(1, 32):
        threshold = round((i - 0.5) / 32.0, 6)
        frame = (i + 16) % 32
        entries.append(
            {
                "threshold": threshold,
                "model": {"type": "minecraft:model", "model": f"{mod_id}:item/{mod_id}_{frame:02d}"},
            }
        )
    entries.append(
        {
            "threshold": round(31.5 / 32.0, 6),
            "model": {"type": "minecraft:model", "model": f"{mod_id}:item/{mod_id}_16"},
        }
    )

    write_json(
        mod_dir / "assets" / mod_id / "items" / f"{mod_id}.json",
        {
            "model": {
                "type": "minecraft:condition",
                "property": "minecraft:has_component",
                "component": "minecraft:lodestone_tracker",
                "on_true": {
                    "type": "minecraft:range_dispatch",
                    "property": "minecraft:compass",
                    "target": "lodestone",
                    "wobble": True,
                    "entries": entries,
                },
                "on_false": {
                    "type": "minecraft:model",
                    "model": f"{mod_id}:item/{mod_id}",
                },
            }
        },
    )


def generate_natures_compass() -> None:
    mod_id = "natures_compass"
    mod_dir = ROOT / "mods" / mod_id
    generate_item_models(mod_id)

    # Horizon data-driven item declaration
    write_json(
        mod_dir / "data" / mod_id / "horizon" / "item" / f"{mod_id}.json",
        {
            "template": "minecraft:compass",
            "max_stack_size": 1,
        },
    )

    # Crafting recipe (classic Nature's Compass)
    write_json(
        mod_dir / "data" / mod_id / "recipe" / f"{mod_id}.json",
        {
            "type": "minecraft:crafting_shaped",
            "pattern": ["SLS", "LCL", "SLS"],
            "key": {
                "S": "#minecraft:saplings",
                "L": "#minecraft:logs",
                "C": "minecraft:compass",
            },
            "result": {"id": f"{mod_id}:{mod_id}", "count": 1},
        },
    )

    # English & Portuguese localization
    write_json(
        mod_dir / "assets" / mod_id / "lang" / "en_us.json",
        {
            f"item.{mod_id}.{mod_id}": "Nature's Compass",
            f"itemGroup.{mod_id}": "Nature's Compass",
            f"gui.{mod_id}.title": "Nature's Compass — Biomes",
            f"gui.{mod_id}.search": "Search",
            f"gui.{mod_id}.reset": "Reset",
            f"gui.{mod_id}.teleport": "Teleport",
            f"gui.{mod_id}.close": "Close",
            f"gui.{mod_id}.filter_hint": "Type to filter biomes...",
            f"gui.{mod_id}.found": "Found",
            f"gui.{mod_id}.not_found": "Not found",
            f"gui.{mod_id}.not_searched": "Not searched",
            f"gui.{mod_id}.searching": "Searching...",
            f"gui.{mod_id}.distance": "%s m",
        },
    )
    write_json(
        mod_dir / "assets" / mod_id / "lang" / "pt_br.json",
        {
            f"item.{mod_id}.{mod_id}": "Bússola da Natureza",
            f"itemGroup.{mod_id}": "Nature's Compass",
            f"gui.{mod_id}.title": "Nature's Compass — Biomas",
            f"gui.{mod_id}.search": "Buscar",
            f"gui.{mod_id}.reset": "Resetar",
            f"gui.{mod_id}.teleport": "Teleportar",
            f"gui.{mod_id}.close": "Fechar",
            f"gui.{mod_id}.filter_hint": "Digite para filtrar biomas...",
            f"gui.{mod_id}.found": "Encontrado",
            f"gui.{mod_id}.not_found": "Não encontrado",
            f"gui.{mod_id}.not_searched": "Não buscado",
            f"gui.{mod_id}.searching": "Buscando...",
            f"gui.{mod_id}.distance": "%s m",
        },
    )


def generate_explorers_compass() -> None:
    mod_id = "explorers_compass"
    mod_dir = ROOT / "mods" / mod_id
    generate_item_models(mod_id)

    # Horizon data-driven item declaration
    write_json(
        mod_dir / "data" / mod_id / "horizon" / "item" / f"{mod_id}.json",
        {
            "template": "minecraft:compass",
            "max_stack_size": 1,
        },
    )

    # Crafting recipe (classic Explorer's Compass)
    write_json(
        mod_dir / "data" / mod_id / "recipe" / f"{mod_id}.json",
        {
            "type": "minecraft:crafting_shaped",
            "pattern": ["WSW", "SCS", "WSW"],
            "key": {
                "W": "minecraft:cobweb",
                "S": "minecraft:cracked_stone_bricks",
                "C": "minecraft:compass",
            },
            "result": {"id": f"{mod_id}:{mod_id}", "count": 1},
        },
    )

    # English & Portuguese localization
    write_json(
        mod_dir / "assets" / mod_id / "lang" / "en_us.json",
        {
            f"item.{mod_id}.{mod_id}": "Explorer's Compass",
            f"itemGroup.{mod_id}": "Explorer's Compass",
            f"gui.{mod_id}.title": "Explorer's Compass — Structures",
            f"gui.{mod_id}.search": "Search",
            f"gui.{mod_id}.reset": "Reset",
            f"gui.{mod_id}.teleport": "Teleport",
            f"gui.{mod_id}.close": "Close",
            f"gui.{mod_id}.filter_hint": "Type to filter structures...",
            f"gui.{mod_id}.found": "Found",
            f"gui.{mod_id}.not_found": "Not found",
            f"gui.{mod_id}.not_searched": "Not searched",
            f"gui.{mod_id}.searching": "Searching...",
            f"gui.{mod_id}.distance": "%s m",
        },
    )
    write_json(
        mod_dir / "assets" / mod_id / "lang" / "pt_br.json",
        {
            f"item.{mod_id}.{mod_id}": "Bússola do Explorador",
            f"itemGroup.{mod_id}": "Explorer's Compass",
            f"gui.{mod_id}.title": "Explorer's Compass — Estruturas",
            f"gui.{mod_id}.search": "Buscar",
            f"gui.{mod_id}.reset": "Resetar",
            f"gui.{mod_id}.teleport": "Teleportar",
            f"gui.{mod_id}.close": "Fechar",
            f"gui.{mod_id}.filter_hint": "Digite para filtrar estruturas...",
            f"gui.{mod_id}.found": "Encontrada",
            f"gui.{mod_id}.not_found": "Não encontrada",
            f"gui.{mod_id}.not_searched": "Não buscada",
            f"gui.{mod_id}.searching": "Buscando...",
            f"gui.{mod_id}.distance": "%s m",
        },
    )


if __name__ == "__main__":
    generate_natures_compass()
    generate_explorers_compass()
    print("Generated JSON assets and data for both compass mods.")
