//! Weapon skills, elemental bursts, on-hit energy/passive effects and damage bonuses.
use mod_api::{prelude::*, *};
use std::sync::OnceLock;
use crate::defs::{self, Passive, WeaponDef};
use crate::state::{self, State};

static P_CRIT: OnceLock<ParticleKey> = OnceLock::new();
static P_HEART: OnceLock<ParticleKey> = OnceLock::new();
static P_ENCHANT: OnceLock<ParticleKey> = OnceLock::new();
static P_SWEEP: OnceLock<ParticleKey> = OnceLock::new();

pub fn register_particles(r: &mut dyn Registrar) {
    let _ = P_CRIT.set(r.particle_key("minecraft:crit"));
    let _ = P_HEART.set(r.particle_key("minecraft:heart"));
    let _ = P_ENCHANT.set(r.particle_key("minecraft:enchant"));
    let _ = P_SWEEP.set(r.particle_key("minecraft:sweep_attack"));
}

fn particles(level: LevelRef, host: &mut dyn ServerHost, key: &OnceLock<ParticleKey>, at: [f64; 3], spread: [f64; 3], count: i32) {
    if let Some(particle) = key.get().copied() {
        let options = ParticleOptions::simple(particle);
        let _ = level.send_particles(host, &options, None, at, spread, 0.05, count);
    }
}

fn skill_sound(ability: &str) -> &'static str {
    match ability {
        "skyward_blade" | "amos_bow" | "mistsplitter_reforged" | "freedom_sworn" => "teyvat_equipment:frost_wind",
        "primordial_jade_winged_spear" | "engulfing_lightning" => "teyvat_equipment:wind_burst",
        "song_of_broken_pines" | "a_teaspoon_of_transcendence" => "teyvat_equipment:wind_smash",
        _ => "teyvat_equipment:burst_ready",
    }
}

pub fn write_hand(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, updated: ItemStack) {
    let place = ItemPlace::PlayerHand { player: player.uuid(), hand };
    let _ = host.transaction(|host, tx| {
        place.edit(host, tx, |s| *s = updated.clone());
        Ok::<(), ()>(())
    });
}

fn damage_around(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    level: LevelRef,
    centre: [f64; 3],
    radius: f64,
    damage: f32,
    hits: i32,
) -> i32 {
    let min = [centre[0] - radius, centre[1] - radius, centre[2] - radius];
    let max = [centre[0] + radius, centre[1] + radius, centre[2] + radius];
    let Some(entities) = level.entities_in(host, min, max) else { return 0 };
    let me = player.entity();
    let mut hit_count = 0;
    for entity in entities {
        if entity == me || entity.is_alive(host) != Some(true) || host.living(entity).is_none() {
            continue;
        }
        let Some(pos) = entity.position(host) else { continue };
        let dx = pos[0] - centre[0];
        let dy = pos[1] - centre[1];
        let dz = pos[2] - centre[2];
        if dx * dx + dy * dy + dz * dz > radius * radius {
            continue;
        }
        for _ in 0..hits.max(1) {
            let _ = entity.hurt(host, "minecraft:player_attack", damage, Some(me), Some(me));
        }
        hit_count += 1;
    }
    hit_count
}

/// `(radius, multiplier, hits, heal fraction)` for skill and burst.
fn ability_shape(ability: &str, burst: bool) -> (f64, f32, i32, f32) {
    match (ability, burst) {
        ("skyward_blade", false) => (4.5, 1.2, 1, 0.06),
        ("skyward_blade", true) => (7.0, 2.2, 1, 0.15),
        ("primordial_jade_winged_spear", false) => (5.0, 1.4, 1, 0.0),
        ("primordial_jade_winged_spear", true) => (6.0, 2.2, 1, 0.0),
        ("amos_bow", false) => (4.0, 1.6, 1, 0.0),
        ("amos_bow", true) => (6.0, 2.6, 1, 0.0),
        ("tome_of_the_eternal_flow", false) => (4.5, 1.4, 1, 0.03),
        ("tome_of_the_eternal_flow", true) => (6.0, 2.0, 1, 0.06),
        ("everlasting_moonglow", false) => (4.5, 0.6, 1, 0.08),
        ("everlasting_moonglow", true) => (6.0, 1.6, 1, 0.20),
        ("engulfing_lightning", false) => (4.5, 1.2, 1, 0.0),
        ("engulfing_lightning", true) => (6.0, 2.8, 1, 0.0),
        ("song_of_broken_pines", false) => (4.5, 0.9, 1, 0.0),
        ("song_of_broken_pines", true) => (6.0, 1.7, 1, 0.0),
        ("mistsplitter_reforged", false) => (4.5, 1.3, 1, 0.0),
        ("mistsplitter_reforged", true) => (6.0, 2.2, 1, 0.0),
        ("freedom_sworn", false) => (4.5, 1.2, 1, 0.04),
        ("freedom_sworn", true) => (6.0, 1.8, 1, 0.08),
        ("a_teaspoon_of_transcendence", false) => (4.5, 1.0, 3, 0.0),
        ("a_teaspoon_of_transcendence", true) => (6.5, 3.0, 1, 0.0),
        _ => (4.0, 1.0, 1, 0.0),
    }
}

/// Server-side right-click cast. Returns true when the click was consumed.
pub fn cast(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: &ItemStack, def: &'static WeaponDef, burst: bool) -> bool {
    let Some(ability) = def.ability else { return false };
    if hand != Hand::Main {
        return false;
    }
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

    let (radius, mult, hits, heal) = ability_shape(ability, burst);
    let mut centre = pos;
    if def.family == defs::Family::Bow || def.family == defs::Family::Catalyst {
        // Bows and catalysts aim their effect in front of the player.
        if let Some(rot) = player.entity().rotation(host) {
            let yaw = f64::from(rot[0]).to_radians();
            let reach = if burst { 8.0 } else { 6.0 };
            centre = [pos[0] - yaw.sin() * reach, pos[1] + 1.0, pos[2] + yaw.cos() * reach];
        }
    }
    let dealt = damage_around(host, player, level, centre, radius, attack * mult, hits);
    if heal > 0.0 {
        let _ = living.heal(host, max_health * heal);
    }
    let _ = level.play_sound(host, skill_sound(ability), centre, SoundSource::Players, if burst { 1.2 } else { 0.9 }, if burst { 0.85 } else { 1.05 });
    particles(level, host, &P_SWEEP, centre, [radius * 0.35, 0.5, radius * 0.35], if burst { 40 } else { 20 });
    if heal > 0.0 {
        particles(level, host, &P_HEART, [pos[0], pos[1] + 1.2, pos[2]], [0.7, 0.4, 0.7], 10);
    } else {
        particles(level, host, &P_CRIT, centre, [radius * 0.3, 0.5, radius * 0.3], 24);
    }

    let mut updated = stack.clone();
    if state.write(&mut updated, def) {
        write_hand(host, player, hand, updated);
    }
    let name = if burst { "元素爆发" } else { "元素战技" };
    let _ = player.action_bar(host, Text::literal(format!("{} · 命中 {} 个目标", name, dealt)));
    true
}

/// On-hit: elemental energy, weapon passives and the switch-bonus trigger.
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
    }

    // Switch bonus: arm the next hit, then clear the pending flag and start cooldown.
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
            // The wasm hit view cannot read the attacker's health; Harbinger keeps its bonus active.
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

/// The Java mod grants 20% of picked-up experience to the held weapon.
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
    let gain = ((event.value.max(0) as f32) * 0.2).max(1.0) as i32;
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
