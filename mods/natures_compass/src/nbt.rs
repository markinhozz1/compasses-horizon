//! Read/write `CompassState` on item stacks via `minecraft:custom_data` and
//! `minecraft:lodestone_tracker` so the item needle points toward the target.

use crate::ids::CUSTOM_DATA_KEY;
use compass_core::{CompassState, SearchStatus};
use horizon_core::nbt::JavaString;
use mod_api::{Compound, ItemStack, Tag};

fn jstr(s: &str) -> JavaString {
    JavaString::from(s)
}

pub fn read_compass_state(stack: &ItemStack) -> CompassState {
    let Some(root) = stack.components().map(|c| c.as_nbt()) else {
        return CompassState::default();
    };
    let Some(Tag::Compound(custom)) = root.get(&jstr("minecraft:custom_data")) else {
        return CompassState::default();
    };
    let Some(Tag::Compound(data)) = custom.get(&jstr(CUSTOM_DATA_KEY)) else {
        return CompassState::default();
    };

    let status = data
        .get(&jstr("status"))
        .and_then(|t| match t {
            Tag::String(s) => Some(SearchStatus::parse(&s.to_string_lossy())),
            _ => None,
        })
        .unwrap_or(SearchStatus::NotSearched);

    let target = data.get(&jstr("target")).and_then(|t| match t {
        Tag::String(s) => {
            let v = s.to_string_lossy();
            (!v.is_empty()).then_some(v)
        }
        _ => None,
    });

    let dimension = data.get(&jstr("dimension")).and_then(|t| match t {
        Tag::String(s) => {
            let v = s.to_string_lossy();
            (!v.is_empty()).then_some(v)
        }
        _ => None,
    });

    let pos = match (
        data.get(&jstr("x")),
        data.get(&jstr("y")),
        data.get(&jstr("z")),
    ) {
        (Some(Tag::Int(x)), Some(Tag::Int(y)), Some(Tag::Int(z))) => Some([*x, *y, *z]),
        _ => None,
    };

    CompassState {
        status,
        target,
        pos,
        dimension,
    }
}

pub fn apply_compass_state(stack: &mut ItemStack, state: &CompassState) {
    let mut inner = Compound::new();
    inner.insert(jstr("status"), Tag::String(jstr(state.status.as_str())));
    if let Some(target) = &state.target {
        inner.insert(jstr("target"), Tag::String(jstr(target)));
    }
    if let Some(dim) = &state.dimension {
        inner.insert(jstr("dimension"), Tag::String(jstr(dim)));
    }
    if let Some([x, y, z]) = state.pos {
        inner.insert(jstr("x"), Tag::Int(x));
        inner.insert(jstr("y"), Tag::Int(y));
        inner.insert(jstr("z"), Tag::Int(z));
    }

    let mut custom = stack
        .components()
        .map(|c| c.as_nbt())
        .and_then(|root| match root.get(&jstr("minecraft:custom_data")) {
            Some(Tag::Compound(existing)) => Some(existing.clone()),
            _ => None,
        })
        .unwrap_or_default();
    custom.insert(jstr(CUSTOM_DATA_KEY), Tag::Compound(inner));

    let mut patch = Compound::new();
    patch.insert(jstr("minecraft:custom_data"), Tag::Compound(custom));

    if let (SearchStatus::Found, Some([x, y, z]), Some(dim)) =
        (state.status, state.pos, state.dimension.as_ref())
    {
        let mut tracker = Compound::new();
        let mut target_tag = Compound::new();
        target_tag.insert(jstr("dimension"), Tag::String(jstr(dim)));
        target_tag.insert(jstr("pos"), Tag::IntArray(vec![x, y, z]));
        tracker.insert(jstr("target"), Tag::Compound(target_tag));
        tracker.insert(jstr("tracked"), Tag::Byte(0));
        patch.insert(jstr("minecraft:lodestone_tracker"), Tag::Compound(tracker));
    } else {
        patch.insert(
            jstr("!minecraft:lodestone_tracker"),
            Tag::Compound(Compound::new()),
        );
    }

    let _ = stack.apply_components(&patch);
}
