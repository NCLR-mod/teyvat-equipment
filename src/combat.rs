//! Weapon skills, elemental bursts, on-hit energy/passive effects and damage bonuses.
//! Each weapon has its own skill routine (dash, frost, rain, ring, channel,
//! thunder, wind vortex, combo) plus custom entities, particles and sounds.
use mod_api::{prelude::*, *};
use crate::defs::{self, Passive, WeaponDef};
use crate::effects::{self, TaskKind};
use crate::state::{self, State};

pub fn register_particles(r: &mut dyn Registrar) {
    effects::register_particles(r);
}

pub fn write_hand(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, updated: ItemStack) {
    let place = ItemPlace::PlayerHand { player: player.uuid(), hand };
    let _ = host.transaction(|host, tx| {
        place.edit(host, tx, |s| *s = updated.clone());
        Ok::<(), ()>(())
    });
}

pub fn pending_lines() -> Vec<String> {
    effects::pending_lines()
}

fn facing_dir(player: PlayerRef, host: &dyn ServerHost) -> [f64; 3] {
    let rot = player.entity().rotation(host).unwrap_or([0.0, 0.0]);
    let yaw = f64::from(rot[0]).to_radians();
    let pitch = f64::from(rot[1]).to_radians();
    [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()]
}

fn dash(host: &mut dyn ServerHost, player: PlayerRef, dir: [f64; 3], speed: f64, lift: f64) {
    let vel = [dir[0] * speed, lift, dir[2] * speed];
    let _ = player.entity().set_velocity(host, vel);
}

fn retreat(host: &mut dyn ServerHost, player: PlayerRef, dir: [f64; 3], speed: f64) {
    let _ = player.entity().set_velocity(host, [-dir[0] * speed, 0.12, -dir[2] * speed]);
}

fn heal(host: &mut dyn ServerHost, player: PlayerRef, frac: f32) {
    if let Some(living) = host.living(player.entity()) {
        if let Some(mh) = living.max_health(host) { let _ = living.heal(host, mh * frac); }
    }
}

fn skill_sound(ability: &str, burst: bool) -> &'static str {
    match (ability, burst) {
        ("skyward_blade", _) | ("mistsplitter_reforged", _) => "teyvat_equipment:frost_wind",
        ("primordial_jade_winged_spear", _) | ("engulfing_lightning", _) => "teyvat_equipment:wind_burst",
        ("song_of_broken_pines", _) | ("a_teaspoon_of_transcendence", _) => "teyvat_equipment:wind_smash",
        ("freedom_sworn", _) => "teyvat_equipment:wind_burst",
        ("amos_bow", true) => "teyvat_equipment:frost_wind",
        _ => "teyvat_equipment:burst_ready",
    }
}

/// Server-side right-click cast. Returns true when the click was consumed.
pub fn cast(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: &ItemStack, def: &'static WeaponDef, burst: bool) -> bool {
    let Some(ability) = def.ability else { return false };
    if hand != Hand::Main { return false; }
    let Some(level) = player.level(host) else { return false };
    let Some(pos) = player.entity().position(host) else { return false };
    let Some(living) = host.living(player.entity()) else { return false };
    let max_health = living.max_health(host).unwrap_or(20.0);
    let attack = living.attribute_value(host, "minecraft:attack_damage").unwrap_or(1.0) as f32;
    let now = level.game_time(host).unwrap_or(0);
    let mut state = State::read(stack, def);
    let ready_key = if burst { state.burst_ready } else { state.skill_ready };
    let cooldown = if burst { def.burst_cooldown } else { def.skill_cooldown };
    if now < ready_key {
        let _ = player.action_bar(host, Text::literal(format!("技能冷却中：{} 秒", ((ready_key - now) + 19) / 20)));
        return true;
    }
    if burst && state.energy + 0.001 < f64::from(def.burst_cost) {
        let _ = player.action_bar(host, Text::literal(format!("元素能量不足：{:.0}/{:.0}", state.energy, def.burst_cost)));
        return true;
    }
    if burst {
        state.energy = (state.energy - f64::from(def.burst_cost)).max(0.0);
        state.burst_ready = now + cooldown;
    } else {
        state.skill_ready = now + cooldown;
    }

    let dir = facing_dir(player, host);
    let aimed = |reach: f64| [pos[0] + dir[0] * reach, pos[1] + dir[1] * reach + 0.8, pos[2] + dir[2] * reach];
    let sfx = skill_sound(ability, burst);
    let mut dealt = 0;

    match (ability, burst) {
        // ---- Skyward Blade: frost dash / falling frost spread -----------------
        ("skyward_blade", false) => {
            dash(host, player, dir, 1.15, 0.28);
            dealt += effects::damage_around(host, Some(player.entity()), level, aimed(2.0), 3.5, attack * 1.2);
            heal(host, player, 0.06);
            effects::fx(level, host, &effects::P_SNOWFLAKE, pos, [0.5, 0.4, 0.5], 18);
        }
        ("skyward_blade", true) => {
            dash(host, player, dir, 0.4, 0.75);
            dealt += effects::damage_around(host, Some(player.entity()), level, aimed(1.5), 7.0, attack * 2.2);
            heal(host, player, 0.15);
            effects::fx(level, host, &effects::P_SNOWFLAKE, pos, [2.2, 0.6, 2.2], 48);
            effects::fx(level, host, &effects::P_FLASH, pos, [0.4, 0.4, 0.4], 4);
            effects::sound(host, level, "minecraft:block.glass.break", pos, 0.9, 0.9);
            effects::schedule(host, level, player, "skyward_blade", TaskKind::Nova, pos, 7.0, attack * 0.5, 0.0, 2, 8);
        }
        // ---- Primordial Jade Winged-Spear: piercing dash / plunge ------------
        ("primordial_jade_winged_spear", false) => {
            dash(host, player, dir, 1.35, 0.22);
            for step in 1..=3 {
                let at = [pos[0] + dir[0] * step as f64 * 1.4, pos[1] + 0.8, pos[2] + dir[2] * step as f64 * 1.4];
                dealt += effects::damage_around(host, Some(player.entity()), level, at, 2.2, attack * 0.7);
                effects::fx(level, host, &effects::P_SPARK, at, [0.3, 0.3, 0.3], 4);
            }
            if let Some(key) = effects::P_JADE_BOOM.get().copied() {
                let _ = level.send_particles(host, &ParticleOptions::simple(key), None, pos, [0.2, 0.2, 0.2], 0.0, 1);
            }
        }
        ("primordial_jade_winged_spear", true) => {
            dash(host, player, dir, 0.35, 0.9);
            dealt += effects::damage_around(host, Some(player.entity()), level, pos, 6.0, attack * 2.2);
            effects::fx(level, host, &effects::P_CLOUD, pos, [1.2, 0.6, 1.2], 22);
            effects::fx(level, host, &effects::P_SPARK, pos, [1.0, 1.0, 1.0], 20);
            effects::sound(host, level, "minecraft:entity.player.attack.sweep", pos, 1.0, 0.9);
            effects::schedule(host, level, player, "primordial_jade_winged_spear", TaskKind::Nova, pos, 6.0, attack * 0.8, 0.0, 2, 8);
        }
        // ---- Amos' Bow: freezing retreat shot / frostflake rain + lotus ------
        ("amos_bow", false) => {
            retreat(host, player, dir, 0.9);
            let at = aimed(4.0);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 3.5, attack * 1.6);
            effects::fx(level, host, &effects::P_SNOWFLAKE, at, [0.7, 0.7, 0.7], 24);
            effects::sound(host, level, "minecraft:entity.snowball.throw", pos, 0.9, 1.2);
            effects::summon(host, level, Some(player), "ice_lotus", at, 1.0, 120);
        }
        ("amos_bow", true) => {
            let at = aimed(5.0);
            effects::summon(host, level, Some(player), "ice_lotus", [at[0], pos[1], at[2]], 1.0, 160);
            effects::summon(host, level, Some(player), "ice_pearl", at, 1.2, 60);
            effects::fx(level, host, &effects::P_SNOWFLAKE, at, [2.0, 0.5, 2.0], 40);
            effects::sound(host, level, "minecraft:entity.snow_golem.shoot", at, 1.0, 1.0);
            effects::schedule(host, level, player, "amos_bow", TaskKind::Rain, at, 4.5, attack * 0.55, 0.0, 10, 5);
        }
        // ---- Tome of the Eternal Flow: water wave / charged beam channel ------
        ("tome_of_the_eternal_flow", false) => {
            let at = aimed(3.5);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 4.0, attack * 1.4);
            heal(host, player, 0.03);
            effects::fx(level, host, &effects::P_SPLASH, at, [1.0, 0.5, 1.0], 26);
            effects::sound(host, level, "minecraft:entity.player.splash", at, 0.9, 1.0);
            effects::summon(host, level, Some(player), "sourcewater_droplet", at, 1.0, 40);
        }
        ("tome_of_the_eternal_flow", true) => {
            let at = aimed(1.5);
            heal(host, player, 0.06);
            effects::summon(host, level, Some(player), "sourcewater_droplet", pos, 1.2, 60);
            effects::fx(level, host, &effects::P_SPLASH, at, [0.8, 0.5, 0.8], 30);
            effects::schedule(host, level, player, "tome_of_the_eternal_flow", TaskKind::TomeBeam, at, 1.3, attack * 1.1, 0.0, 6, 6);
        }
        // ---- Everlasting Moonglow: healing ring / healing field -----------------
        ("everlasting_moonglow", false) => {
            dealt += effects::damage_around(host, Some(player.entity()), level, pos, 4.5, attack * 0.6);
            heal(host, player, 0.08);
            effects::fx(level, host, &effects::P_HEART, [pos[0], pos[1] + 1.0, pos[2]], [0.8, 0.5, 0.8], 14);
            effects::fx(level, host, &effects::P_SPLASH, pos, [0.8, 0.4, 0.8], 18);
            effects::summon(host, level, Some(player), "bake_kurage", pos, 1.0, 80);
        }
        ("everlasting_moonglow", true) => {
            heal(host, player, 0.20);
            effects::fx(level, host, &effects::P_HEART, [pos[0], pos[1] + 1.2, pos[2]], [1.4, 0.8, 1.4], 30);
            effects::fx(level, host, &effects::P_SPLASH, pos, [1.6, 0.5, 1.6], 36);
            effects::sound(host, level, "minecraft:block.beacon.activate", pos, 0.9, 1.2);
            effects::summon(host, level, Some(player), "bake_kurage", pos, 1.4, 160);
            effects::schedule(host, level, player, "everlasting_moonglow", TaskKind::HealField, pos, 5.0, attack * 0.3, 0.04, 6, 10);
        }
        // ---- Engulfing Lightning: thunder slash / lightning strikes ------------
        ("engulfing_lightning", false) => {
            let at = aimed(2.0);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 4.5, attack * 1.2);
            effects::fx(level, host, &effects::P_SPARK, at, [1.0, 0.8, 1.0], 24);
            effects::sound(host, level, "minecraft:item.trident.riptide_1", pos, 0.9, 1.1);
        }
        ("engulfing_lightning", true) => {
            let at = aimed(4.0);
            effects::summon(host, level, Some(player), "raiden_effect", at, 1.0, 20);
            effects::fx(level, host, &effects::P_SPARK, at, [1.2, 1.5, 1.2], 30);
            effects::schedule(host, level, player, "engulfing_lightning", TaskKind::Thunder, at, 3.5, attack * 2.4, 0.0, 4, 9);
        }
        // ---- Song of Broken Pines: resonance ring / sword & full ring -----------
        ("song_of_broken_pines", false) => {
            dealt += effects::damage_around(host, Some(player.entity()), level, pos, 4.5, attack * 0.9);
            effects::fx(level, host, &effects::P_CLOUD, pos, [1.0, 0.4, 1.0], 18);
            effects::sound(host, level, "minecraft:block.amethyst_block.chime", pos, 0.9, 0.8);
            effects::schedule(host, level, player, "song_of_broken_pines", TaskKind::PinesPulse, pos, 4.5, attack * 0.35, 0.0, 2, 8);
        }
        ("song_of_broken_pines", true) => {
            let at = aimed(2.5);
            effects::summon(host, level, Some(player), "pines_sword", at, 1.2, 40);
            effects::fx(level, host, &effects::P_CLOUD, pos, [1.8, 0.6, 1.8], 30);
            effects::fx(level, host, &effects::P_SWEEP, pos, [1.2, 0.5, 1.2], 24);
            effects::sound(host, level, "minecraft:block.amethyst_block.resonate", pos, 1.0, 0.8);
            effects::schedule(host, level, player, "song_of_broken_pines", TaskKind::PinesPulse, pos, 4.5, attack * 0.4, 0.0, 7, 10);
        }
        // ---- Mistsplitter Reforged: frost slash / frostflake storms -------------
        ("mistsplitter_reforged", false) => {
            let at = aimed(2.5);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 4.5, attack * 1.3);
            effects::fx(level, host, &effects::P_SNOWFLAKE, at, [1.0, 0.6, 1.0], 26);
            effects::sound(host, level, "minecraft:block.glass.hit", at, 0.8, 1.3);
        }
        ("mistsplitter_reforged", true) => {
            let at = aimed(3.0);
            effects::summon(host, level, Some(player), "frostflake_storm", at, 1.2, 80);
            effects::fx(level, host, &effects::P_SNOWFLAKE, at, [1.5, 0.8, 1.5], 36);
            effects::fx(level, host, &effects::P_FLASH, at, [0.3, 0.3, 0.3], 3);
            effects::schedule(host, level, player, "mistsplitter_reforged", TaskKind::FrostStorm, at, 4.5, attack * 0.5, 0.0, 10, 5);
        }
        // ---- Freedom-Sworn: wind slash / vortex + aftermath ---------------------
        ("freedom_sworn", false) => {
            dealt += effects::damage_around(host, Some(player.entity()), level, aimed(2.0), 4.5, attack * 1.2);
            heal(host, player, 0.04);
            effects::fx(level, host, &effects::P_CLOUD, pos, [1.0, 0.4, 1.0], 18);
            effects::sound(host, level, "teyvat_equipment:wind_burst", pos, 0.9, 1.1);
        }
        ("freedom_sworn", true) => {
            let at = aimed(2.0);
            effects::summon(host, level, Some(player), "freedom_wind", at, 1.2, 48);
            effects::fx(level, host, &effects::P_CLOUD, at, [1.8, 0.6, 1.8], 30);
            if let Some(key) = effects::P_WIND_GUST.get().copied() {
                let _ = level.send_particles(host, &ParticleOptions::simple(key), None, at, [1.2, 0.6, 1.2], 0.02, 16);
            }
            heal(host, player, 0.08);
            effects::schedule(host, level, player, "freedom_sworn", TaskKind::WindVortex, at, 5.0, attack * 0.4, 0.0, 7, 6);
        }
        // ---- A Teaspoon of Transcendence: multi-slash combo / final slash --------
        ("a_teaspoon_of_transcendence", false) => {
            let at = aimed(2.5);
            for i in 0..3 {
                let p = [at[0], at[1] + i as f64 * 0.2, at[2]];
                dealt += effects::damage_around(host, Some(player.entity()), level, p, 4.5, attack * 0.8);
                effects::fx(level, host, &effects::P_SWEEP, p, [0.8, 0.4, 0.8], 10);
            }
            effects::sound(host, level, "minecraft:entity.player.attack.sweep", pos, 0.9, 1.2);
        }
        ("a_teaspoon_of_transcendence", true) => {
            let at = aimed(3.0);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 6.5, attack * 3.0);
            effects::fx(level, host, &effects::P_SWEEP, at, [1.6, 0.6, 1.6], 32);
            effects::fx(level, host, &effects::P_FLASH, at, [0.4, 0.4, 0.4], 4);
            effects::sound(host, level, "minecraft:item.trident.thunder", at, 0.8, 1.3);
            effects::schedule(host, level, player, "a_teaspoon_of_transcendence", TaskKind::Nova, at, 5.0, attack * 0.9, 0.0, 3, 5);
        }
        _ => {
            let at = aimed(2.0);
            dealt += effects::damage_around(host, Some(player.entity()), level, at, 4.0, attack);
            effects::fx(level, host, &effects::P_SWEEP, at, [0.8, 0.4, 0.8], 14);
        }
    }

    let at = aimed(2.0);
    effects::sound(host, level, sfx, at, if burst { 1.15 } else { 0.85 }, if burst { 0.85 } else { 1.05 });
    if dealt == 0 {
        effects::fx(level, host, &effects::P_CRIT, at, [0.6, 0.4, 0.6], 12);
    }

    let mut updated = stack.clone();
    if state.write(&mut updated, def) {
        write_hand(host, player, hand, updated);
    }
    let name = if burst { "元素爆发" } else { "元素战技" };
    let _ = player.action_bar(host, Text::literal(format!("{} · 命中 {} 个目标", name, dealt)));
    true
}

/// On-hit: elemental energy, config-driven particle chance, passives and switch bonus.
pub fn hurt_enemy(host: &mut dyn ServerHost, event: &mut HurtEnemyEvent<'_>) {
    let id = event.stack.item().id(host);
    let Some(def) = defs::by_id(&id) else { return };
    let Some(player) = host.players().acting_player() else { return };
    let Some(level) = player.level(host) else { return };
    let now = level.game_time(host).unwrap_or(0);
    let mut state = State::read(event.stack, def);
    let mut changed = false;

    if def.ability.is_some() && state.energy < f64::from(def.capacity) {
        state.energy = (state.energy + 10.0).min(f64::from(def.capacity));
        changed = true;
        // Config-driven chance to spawn a custom elemental particle entity.
        let chance = crate::config::get().particle_chance;
        if chance > 0.0 {
            let roll = ((now as u64).wrapping_mul(6364136223846793005).wrapping_add(event.entity as u64) >> 33) % 1000;
            if (roll as f64) < chance * 1000.0 {
                if let Some(pp) = player.entity().position(host) {
                    effects::summon(host, level, Some(player), "elemental_particle", [pp[0], pp[1] + 1.2, pp[2]], 1.0, 40);
                }
            }
        }
    }

    if def.passive == Passive::Switch {
        if state.switch_until > 0 {
            state.switch_until = 0;
            state.switch_ready = now + def.cooldown;
            changed = true;
        } else if now >= state.switch_ready {
            state.switch_until = 1;
            changed = true;
        }
    }

    let Some(living) = host.living(player.entity()) else { return };
    let max_health = living.max_health(host).unwrap_or(20.0);
    match def.passive {
        Passive::ParticleHeal => {
            if now % 4 == 0 {
                let _ = living.heal(host, max_health * state.bonus_ratio(def) as f32);
            }
        }
        Passive::CritHeal | Passive::BlackSword => {
            if now % 2 == 0 {
                let _ = living.heal(host, max_health * state.crit_ratio(def) as f32);
            }
        }
        _ => {}
    }

    if changed {
        let mut updated = event.stack.clone();
        if state.write(&mut updated, def) {
            write_hand(host, player, Hand::Main, updated);
        }
    }
}

/// Weapon passive damage bonus for an incoming hit.
pub fn incoming_damage(level: &mut dyn LevelRandomHost, event: &mut LivingIncomingDamageEvent<'_>) -> Flow {
    let Some(stack) = event.weapon else { return Flow::Continue };
    let Some(def) = crate::def_for_key(stack.item()) else { return Flow::Continue };
    let state = State::read(stack, def);
    let mut factor = 1.0f32;

    if matches!(def.passive, Passive::Damage | Passive::BlackSword) {
        let pos = [
            event.victim.position[0].floor() as i32,
            event.victim.position[1].floor() as i32,
            event.victim.position[2].floor() as i32,
        ];
        let applies = match def.condition.unwrap_or("any_target") {
            "target_is_slime_like" => event.kind.contains("slime") || event.kind.contains("magma_cube"),
            "target_in_water_or_rain" | "target_in_water_or_rain_or_thunder" => {
                level.is_raining_at(pos)
                    || level.fluid_state(pos).is_some_and(|f| f.amount > 0)
            }
            "attacker_health_above_90_percent" | "any_target" => true,
            _ => false,
        };
        if applies {
            factor += state.bonus_ratio(def) as f32;
        }
    }
    if def.passive == Passive::Switch && state.switch_until > 0 {
        factor += state.bonus_ratio(def) as f32;
    }
    if factor != 1.0 {
        let damage = event.container.new_damage();
        event.container.set_new_damage(damage * factor);
    }
    Flow::Continue
}

/// The Java mod grants a configurable percentage of picked-up experience to the held weapon.
pub fn pickup_xp(host: &mut dyn ServerHost, event: &mut PickupXpEvent<'_>) -> Flow {
    let Some(player) = host.player(event.player) else { return Flow::Continue };
    let Some(slot) = player.selected_slot(host) else { return Flow::Continue };
    let Some(living) = host.living(player.entity()) else { return Flow::Continue };
    let Some(mut stack) = living.hand_item(host, Hand::Main) else { return Flow::Continue };
    let id = stack.item().id(host);
    let Some(def) = defs::by_id(&id) else { return Flow::Continue };
    if def.max_enhancement <= 0 {
        return Flow::Continue;
    }
    let pct = crate::config::get().xp_pickup_percent;
    if pct <= 0 { return Flow::Continue; }
    let gain = ((event.value.max(0) as f32) * (pct as f32 / 100.0)).max(1.0) as i32;
    let mut state = State::read(&stack, def);
    state::add_xp(&mut state, def, gain);
    if state.write(&mut stack, def) {
        let _ = player.update_inventory_slot(host, slot as u32, stack);
    }
    Flow::Continue
}

pub fn ability_label(ability: &str) -> &'static str {
    match ability {
        "skyward_blade" => "天空之刃",
        "primordial_jade_winged_spear" => "和璞鸢",
        "amos_bow" => "阿莫斯之弓",
        "tome_of_the_eternal_flow" => "万世流涌大典",
        "everlasting_moonglow" => "不灭月华",
        "engulfing_lightning" => "薙草之稻光",
        "song_of_broken_pines" => "松籁响起之时",
        "mistsplitter_reforged" => "雾切之回光",
        "freedom_sworn" => "苍古自由之誓",
        "a_teaspoon_of_transcendence" => "超验之匙",
        _ => "元素技能",
    }
}
