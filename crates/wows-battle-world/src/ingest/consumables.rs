use bevy_ecs::world::World;
use wows_replays::analyzer::battle_controller::state::ActiveConsumable;
use wows_replays::analyzer::battle_controller::state::ConsumableInventory;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wowsunpack::game_params::types::Seconds;
use wowsunpack::game_types::ChargeCount;
use wowsunpack::game_types::Consumable;
use wowsunpack::game_types::ConsumableUsageParams;
use wowsunpack::recognized::Recognized;

use crate::components::Consumables;
use crate::components::GameId;
use crate::resources::EntityIndex;

/// Record an activation of `consumable` by `entity`, and use a charge of the
/// slot it came from. In a merged session several recordings report the same
/// activation, each at its own clock a moment apart; a report matching one
/// already recorded (same consumable and targeting, within
/// `SAME_ACTIVATION` seconds) is that activation and is dropped. No
/// consumable recharges that fast, so two real activations never match.
pub fn handle_consumable(
    entity: EntityId,
    consumable: Recognized<Consumable>,
    duration: Option<Seconds>,
    usage_params: Option<ConsumableUsageParams>,
    clock: GameClock,
    world: &mut World,
) {
    let ecs_entity = {
        if let Some(e) = world.resource::<EntityIndex>().get(entity) {
            e
        } else {
            let e = world.spawn((GameId(entity),)).id();
            world.resource_mut::<EntityIndex>().insert(entity, e);
            e
        }
    };

    const SAME_ACTIVATION: f32 = 1.0;

    let activation = ActiveConsumable { consumable: consumable.clone(), activated_at: clock, duration, usage_params };
    let active_until = activation.ends_at();

    let Ok(mut entity_ref) = world.get_entity_mut(ecs_entity) else { return };

    if let Some(mut cons) = entity_ref.get_mut::<Consumables>() {
        let reported = cons.active.iter().rev().any(|seen| {
            seen.consumable == activation.consumable
                && seen.usage_params == activation.usage_params
                && (seen.activated_at - activation.activated_at).abs() <= SAME_ACTIVATION
        });
        if reported {
            return;
        }
        cons.active.push(activation);
        if let Some(slot) = pick_inventory_slot(&mut cons.slots, &consumable) {
            slot.charges_used = slot.charges_used.saturating_add(1);
            slot.active_until = active_until;
        }
    } else {
        entity_ref.insert(Consumables { active: vec![activation], slots: Vec::new() });
    }
}

fn pick_inventory_slot<'a>(
    inv: &'a mut [ConsumableInventory],
    consumable: &Recognized<Consumable>,
) -> Option<&'a mut ConsumableInventory> {
    inv.iter_mut().find(|slot| {
        slot.consumable.known() == consumable.known()
            && match slot.charges_remaining() {
                ChargeCount::Unlimited => true,
                ChargeCount::Finite(n) => n > 0,
            }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active(world: &mut World, entity: EntityId) -> Vec<GameClock> {
        let ecs_entity = world.resource::<EntityIndex>().get(entity).expect("indexed");
        let consumables = world.entity(ecs_entity).get::<Consumables>().expect("has consumables");
        consumables.active.iter().map(|activation| activation.activated_at).collect()
    }

    /// Two recordings report the same support drop a moment apart; it counts
    /// once. The same consumable sent again later, or to another ship, is a
    /// separate activation.
    #[test]
    fn an_activation_two_recordings_report_counts_once() {
        let mut world = World::new();
        world.insert_resource(EntityIndex::default());
        let caster = EntityId::from(512253u32);
        let consumable = Recognized::Known(Consumable::TacticalBuffGunBoost);
        let to = |target_id: u64| Some(ConsumableUsageParams::Entity { target_type: 0, target_id });
        let duration = Some(Seconds::new(0.0));

        handle_consumable(caster, consumable.clone(), duration, to(512243), GameClock(254.97), &mut world);
        handle_consumable(caster, consumable.clone(), duration, to(512243), GameClock(255.2), &mut world);
        handle_consumable(caster, consumable.clone(), duration, to(512283), GameClock(255.3), &mut world);
        handle_consumable(caster, consumable, duration, to(512243), GameClock(273.27), &mut world);

        assert_eq!(active(&mut world, caster), vec![GameClock(254.97), GameClock(255.3), GameClock(273.27)]);
    }
}
