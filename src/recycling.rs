//! Lava-cauldron weapon recycling (Java `LavaCauldronRecycling` + `RecyclingQueue`).
//! Dropped 1–4 star weapons that fall into the lava surface are turned into
//! amethyst shards (or the configured output): the 1–4 star base return plus
//! invested enhancement experience divided by the output's material value.
use mod_api::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use crate::config;
use crate::defs;
use crate::effects;
use crate::state::{self, State};

#[derive(Clone, Copy)]
struct Refund { count: i32 }

fn refund_for(stack: &ItemStack, def: &'static defs::WeaponDef, host: &dyn ServerHost, id: &str) -> Option<Refund> {
    if def.stars >= 5 || stack.count() != 1 { return None; }
    let cfg = config::get();
    let output_xp = cfg.materials.iter().find(|(m, _)| *m == cfg.recycle_output).map(|(_, xp)| *xp).unwrap_or(0);
    if output_xp <= 0 { return None; }
    let st = State::read(stack, def);
    let mut xp: i64 = i64::from(st.xp);
    let costs = cfg.level_costs;
    for lvl in 1..=st.enhancement.max(0) as usize {
        xp += i64::from(costs.get(lvl.saturating_sub(1)).copied().unwrap_or(costs[9]));
    }
    let base = cfg.recycle_base[(def.stars as usize).saturating_sub(1).min(3)];
    let count = base + (xp / i64::from(output_xp)) as i32;
    let _ = (host, id);
    if count > 0 { Some(Refund { count }) } else { None }
}

fn inside_cauldron(level: LevelRef, host: &mut dyn ServerHost, pos: [f64; 3]) -> Option<[i32; 3]> {
    for dy in [0, 1] {
        let block = [pos[0].floor() as i32, (pos[1] - dy as f64).floor() as i32, pos[2].floor() as i32];
        if let Some(st) = level.block_state(host, block) {
            if let Some(name) = host.block_state_string(st) {
                if name.starts_with("minecraft:lava_cauldron") {
                    let fx = pos[0] - block[0] as f64;
                    let fy = pos[1] - block[1] as f64;
                    let fz = pos[2] - block[2] as f64;
                    if fy <= 0.9375 && fy >= 0.25 && fx >= 0.125 && fx <= 0.875 && fz >= 0.125 && fz <= 0.875 {
                        return Some(block);
                    }
                }
            }
        }
    }
    None
}

static NEXT_SCAN: OnceLock<Mutex<HashMap<u128, i64>>> = OnceLock::new();
static PROTECTED: OnceLock<Mutex<HashMap<u32, i64>>> = OnceLock::new();

/// Called from `server_tick`: scan item entities near online players for
/// dropped weapons passing through a lava cauldron's inner opening.
pub fn server_tick(host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
    let ServerTickPhase::ServerTickEnd { world_running: true } = event.phase else { return };
    let _ = event;
    let levels = host.levels().list_levels();
    for level in levels {
        let now = level.game_time(host).unwrap_or(0);
        let Some(players) = level.online_players(host) else { continue };
        for player in players {
            let Some(ppos) = player.entity().position(host) else { continue };
            let Some(entities) = level.entities_in(host, [ppos[0]-12.0, ppos[1]-8.0, ppos[2]-12.0], [ppos[0]+12.0, ppos[1]+8.0, ppos[2]+12.0]) else { continue };
            for ent in entities {
                if host.item_entity(ent).is_none() { continue; }
                let Some(pos) = ent.position(host) else { continue };
                let Some(cauldron) = inside_cauldron(level, host, pos) else { continue };
                let Some(item) = host.item_entity(ent) else { continue };
                let Some(stack) = item.stack(host) else { continue };
                let item_id = stack.item().id(host);
                let Some(def) = defs::by_id(&item_id) else { continue };
                match refund_for(&stack, def, host, &item_id) {
                    Some(r) => {
                        let _ = ent.remove(host, RemovalReason::Discarded);
                        let cfg = config::get();
                        let mut item_nbt = Compound::new();
                        item_nbt.insert("id".into(), Tag::String(cfg.recycle_output.as_str().into()));
                        item_nbt.insert("count".into(), Tag::Int(r.count));
                        let mut nbt = Compound::new();
                        nbt.insert("Item".into(), Tag::Compound(item_nbt));
                        let dim = level.dimension().id(host).unwrap_or_else(|| "minecraft:overworld".to_owned());
                        let _ = host.summon(&dim, "minecraft:item", [cauldron[0] as f64 + 0.5, cauldron[1] as f64 + 1.1, cauldron[2] as f64 + 0.5], nbt);
                        let c = [cauldron[0] as f64 + 0.5, cauldron[1] as f64 + 1.0, cauldron[2] as f64 + 0.5];
                        effects::fx(level, host, &effects::P_WITCH, c, [0.25, 0.2, 0.25], 12);
                        effects::sound(host, level, "minecraft:entity.generic.extinguish_fire", c, 0.5, 1.2);
                        effects::sound(host, level, "minecraft:block.amethyst_block.chime", c, 0.8, 1.1);
                        let _ = now;
                    }
                    None => {
                        if def.stars < 5 && stack.count() == 1 {
                            // Return the protected weapon outside the cauldron rim.
                            let dir = if pos[0] < cauldron[0] as f64 + 0.5 { -1.0 } else { 1.0 };
                            let _ = ent.teleport_to(host, [cauldron[0] as f64 + 0.5 + dir * 0.75, cauldron[1] as f64 + 1.1, cauldron[2] as f64 + 0.5], None);
                            let _ = ent.set_velocity(host, [dir * 0.2, 0.32, 0.0]);
                            PROTECTED.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner()).insert(ent.id(), now + 100);
                            effects::sound(host, level, "minecraft:entity.generic.extinguish_fire", pos, 0.5, 1.2);
                        }
                    }
                }
            }
        }
    }
    let _ = state::ENHANCEMENT_COSTS;
    let _ = NEXT_SCAN.get_or_init(|| Mutex::new(HashMap::new()));
}
