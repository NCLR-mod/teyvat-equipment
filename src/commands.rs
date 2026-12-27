//! `/teyvat_equipment enhance [levels] | refine [ranks] | charge | pending`
use mod_api::*;
use crate::combat;
use crate::defs;
use crate::state::{self, State};

pub fn register(commands: &mut Vec<Command>) {
    for usage in [
        "teyvat_equipment enhance [levels:integer]",
        "teyvat_equipment refine [ranks:integer]",
        "teyvat_equipment charge",
        "teyvat_equipment pending",
    ] {
        commands.push(Command::op(usage, 2));
    }
}

fn arg_int(inv: &CommandInvocation, name: &str) -> Option<i32> {
    inv.arguments.iter().find(|a| a.name == name).and_then(|a| match a.value {
        CommandArgumentValue::Integer(v) => Some(v),
        _ => None,
    })
}

fn held_weapon(host: &mut dyn ServerHost, player: PlayerRef) -> Option<(ItemStack, &'static defs::WeaponDef)> {
    let living = host.living(player.entity())?;
    let stack = living.hand_item(host, Hand::Main)?;
    let def = defs::by_id(&stack.item().id(host))?;
    Some((stack, def))
}

pub fn run(host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
    let path: Vec<&str> = event.command.literals.iter().map(|s| s.as_str()).collect();
    if path.first().copied() != Some("teyvat_equipment") {
        return Flow::Continue;
    }
    let sub = path.get(1).copied().unwrap_or("");
    let player = match event.source {
        CommandSource::Player { player, .. } => *player,
        _ => {
            return Flow::Cancel;
        }
    };
    match sub {
        "enhance" | "refine" => {
            let refine = sub == "refine";
            let amount = if refine { arg_int(event.command, "ranks") } else { arg_int(event.command, "levels") }.unwrap_or(1).max(1);
            let Some((stack, def)) = held_weapon(host, player) else {
                let _ = player.tell(host, Text::literal("主手物品不是提瓦特武器"));
                return Flow::Cancel;
            };
            let mut st = State::read(&stack, def);
            let previous = if refine { st.refinement } else { st.enhancement };
            let limit = if refine { def.max_refinement } else { def.max_enhancement };
            let next = (previous + amount).min(limit);
            if next == previous {
                let _ = player.tell(host, Text::literal("已达到上限"));
                return Flow::Cancel;
            }
            if refine {
                st.refinement = next;
            } else {
                st.enhancement = next;
                if next == limit { st.xp = 0; }
            }
            let mut updated = stack.clone();
            if st.write(&mut updated, def) {
                combat::write_hand(host, player, Hand::Main, updated.clone());
                if let Some(level) = player.level(host) {
                    if let Some(pos) = player.entity().position(host) {
                        let snd = if st.fully_upgraded(def) { "teyvat_equipment:weapon_transform" } else { "teyvat_equipment:weapon_upgrade" };
                        let _ = level.play_sound(host, snd, pos, SoundSource::Players, 0.9, 1.0);
                    }
                }
            }
            let msg = if refine {
                format!("精炼等级提升至 {}", next)
            } else {
                format!("强化等级提升至 +{}", next)
            };
            let _ = player.tell(host, Text::literal(msg));
        }
        "charge" => {
            let Some((stack, def)) = held_weapon(host, player) else {
                let _ = player.tell(host, Text::literal("主手物品不是提瓦特武器"));
                return Flow::Cancel;
            };
            if def.ability.is_none() || def.capacity <= 0.0 {
                let _ = player.tell(host, Text::literal("该武器没有元素能量"));
                return Flow::Cancel;
            }
            let mut st = State::read(&stack, def);
            st.energy = f64::from(def.capacity);
            let mut updated = stack.clone();
            if st.write(&mut updated, def) {
                combat::write_hand(host, player, Hand::Main, updated);
            }
            let _ = player.tell(host, Text::literal(format!("元素能量已充满：{:.0}", def.capacity)));
        }
        "pending" => {
            let lines = combat::pending_lines();
            if lines.is_empty() {
                let _ = player.tell(host, Text::literal("当前维度没有待触发的技能效果"));
            } else {
                for l in lines {
                    let _ = player.tell(host, Text::literal(l));
                }
            }
        }
        _ => {}
    }
    Flow::Cancel
}
