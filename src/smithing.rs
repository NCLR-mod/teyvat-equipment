//! Enhancement / refinement at a smithing table.
//!
//! The Java mod registers its own smithing recipes: a weapon plus an enhancement
//! material adds enhancement experience; two copies of the same weapon merge
//! their refinement ranks. Horizon has one `prepare_smithing` answer, so the
//! result is computed from the three input slots directly.
use mod_api::{prelude::*, *};
use crate::defs;
use crate::state::{self, State};

pub const SOUND_UPGRADE: &str = "teyvat_equipment:weapon_upgrade";
pub const SOUND_TRANSFORM: &str = "teyvat_equipment:weapon_transform";

pub fn prepare(host: &mut dyn ServerHost, event: &mut PrepareSmithingEvent<'_>) -> Option<ItemStack> {
    let player = host.player(event.player)?;
    let menu = player.container_menu(host)?;
    if menu.slot(host, 0).flatten().is_some() {
        return None;
    }
    let base = menu.slot(host, 1).flatten()?;
    let addition = menu.slot(host, 2).flatten()?;
    let base_id = base.item().id(host);
    let def = defs::by_id(&base_id)?;
    let base_state = State::read(&base, def);
    let add_id = addition.item().id(host);

    let mut result = base.clone();
    let mut new_state = base_state;

    if add_id == base_id {
        // Refinement: merge the duplicate weapon's rank.
        let add_state = State::read(&addition, def);
        if base_state.refinement >= def.max_refinement {
            return None;
        }
        new_state.refinement = (base_state.refinement + add_state.refinement).min(def.max_refinement);
        new_state.write(&mut result, def);
        return Some(result);
    }

    let xp = state::material_xp(&add_id);
    if xp <= 0 || base_state.enhancement >= def.max_enhancement {
        return None;
    }
    state::add_xp(&mut new_state, def, xp);
    if new_state.enhancement == base_state.enhancement && new_state.xp == base_state.xp {
        return None;
    }
    new_state.write(&mut result, def);
    Some(result)
}

pub fn smithed(host: &mut dyn ServerHost, event: &mut PlayerItemSmithedEvent<'_>) {
    let Some(def) = defs::by_id(&event.result.item().id(host)) else { return };
    let Some(player) = host.player(event.player) else { return };
    let Some(level) = player.level(host) else { return };
    let Some(pos) = player.entity().position(host) else { return };
    let state = State::read(event.result, def);
    let sound = if state.fully_upgraded(def) { SOUND_TRANSFORM } else { SOUND_UPGRADE };
    let _ = level.play_sound(host, sound, pos, SoundSource::Players, 0.9, 1.0);
}
