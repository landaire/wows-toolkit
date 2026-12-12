//! Ship buffs from the vehicle `state.buffs.buffItems` list.
//!
//! In a merged session every recording that sees a vehicle receives the same
//! positional list updates. Applying each recording's copy would splice every
//! change in twice, so one recording owns each vehicle's list at a time: the
//! one whose EntityCreate seeded it, else the first that sent an update. The
//! owner gives the list up when the vehicle leaves its view, and the next
//! recording to send an update takes it over. Only the primary's EntityCreate
//! and EntityLeave reach the merged world, so a secondary keeps a list it took
//! over until the primary sees the vehicle again.

use std::collections::HashMap;

use bevy_ecs::world::World;
use tracing::warn;
use wows_replays::nested_property_path::PropertyNestLevel;
use wows_replays::nested_property_path::UpdateAction;
use wows_replays::packet2::PropertyUpdatePacket;
use wows_replays::types::EntityId;
use wows_replays::types::GameClock;
use wows_replays::types::GameParamId;
use wowsunpack::game_params::types::Seconds;
use wowsunpack::rpc::typedefs::ArgValue;

use crate::components::BuffRecord;
use crate::components::BuffStartTime;
use crate::components::ShipBuff;
use crate::components::ShipBuffs;
use crate::components::Vehicle;
use crate::ids::Perspective;
use crate::resources::EntityIndex;

/// Replace a vehicle's buff list with the one its EntityCreate `state`
/// carries, and give the list to `perspective`. A buff that is the same
/// application as one already listed (same params and `startTime`) stays the
/// same record, so a ship that leaves and re-enters view keeps its countdowns;
/// the rest of the old list is closed at `clock`.
pub fn seed_ship_buffs(
    entity_id: EntityId,
    props: &HashMap<&str, ArgValue<'_>>,
    clock: GameClock,
    perspective: Perspective,
    world: &mut World,
) {
    let Some(items) = props.get("state").and_then(buff_items) else {
        return;
    };
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };
    let Ok(mut entity) = world.get_entity_mut(ecs_entity) else {
        return;
    };
    if !entity.contains::<Vehicle>() {
        return;
    }

    let mut buffs = entity.take::<ShipBuffs>().unwrap_or_default();
    buffs.owner = Some(perspective);
    let ShipBuffs { live, history, .. } = &mut buffs;
    let mut previous = std::mem::take(live);
    for item in items {
        let entry = parse_buff_item(item, clock).map(|buff| {
            let same = |old: &Option<usize>| {
                old.is_some_and(|index| {
                    let old = &history[index].buff;
                    old.params_id == buff.params_id && old.start_time == buff.start_time
                })
            };
            match previous.iter().position(same).and_then(|position| previous.remove(position)) {
                Some(index) => index,
                None => record(history, buff),
            }
        });
        live.push(entry);
    }
    close(history, previous, clock);
    entity.insert(buffs);
}

/// Give up `perspective`'s hold on a vehicle's buff list when the vehicle
/// leaves its view, so another recording that still sees it can follow it.
pub fn release_ship_buffs(entity_id: EntityId, perspective: Perspective, world: &mut World) {
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(entity_id) else {
        return;
    };
    let Ok(mut entity) = world.get_entity_mut(ecs_entity) else {
        return;
    };
    if let Some(mut buffs) = entity.get_mut::<ShipBuffs>()
        && buffs.owner == Some(perspective)
    {
        buffs.owner = None;
    }
}

/// Apply a nested `state.buffs.buffItems` list update to the vehicle's buffs,
/// unless another recording owns the list.
pub fn handle_buff_items_update(
    update: &PropertyUpdatePacket<'_>,
    clock: GameClock,
    perspective: Perspective,
    world: &mut World,
) {
    if update.property != "state" {
        return;
    }
    let [PropertyNestLevel::DictKey("buffs"), PropertyNestLevel::DictKey("buffItems")] =
        update.update_cmd.levels.as_slice()
    else {
        return;
    };
    let Some(ecs_entity) = world.resource::<EntityIndex>().get(update.entity_id) else {
        return;
    };
    let Ok(mut entity) = world.get_entity_mut(ecs_entity) else {
        return;
    };
    if !entity.contains::<ShipBuffs>() {
        entity.insert(ShipBuffs::default());
    }
    let Some(mut buffs) = entity.get_mut::<ShipBuffs>() else {
        return;
    };
    if buffs.owner.is_some_and(|owner| owner != perspective) {
        return;
    }

    buffs.owner = Some(perspective);
    let ShipBuffs { live, history, .. } = &mut *buffs;
    let removed = apply_list_update(live, &update.update_cmd.action, |item| {
        parse_buff_item(item, clock).map(|buff| record(history, buff))
    });
    close(history, removed, clock);
}

fn record(history: &mut Vec<BuffRecord>, buff: ShipBuff) -> usize {
    history.push(BuffRecord { buff, removed_at: None });
    history.len() - 1
}

fn close(history: &mut [BuffRecord], removed: Vec<Option<usize>>, clock: GameClock) {
    for index in removed.into_iter().flatten() {
        history[index].removed_at = Some(clock);
    }
}

fn buff_items<'a, 'b>(state: &'a ArgValue<'b>) -> Option<&'a [ArgValue<'b>]> {
    let buffs = as_dict(state)?.get("buffs")?;
    match as_dict(buffs)?.get("buffItems")? {
        ArgValue::Array(items) => Some(items),
        _ => None,
    }
}

/// One `buffItems` entry. The server writes a negative duration for a buff
/// without a time limit.
fn parse_buff_item(item: &ArgValue<'_>, clock: GameClock) -> Option<ShipBuff> {
    let fields = as_dict(item)?;
    let params_id = GameParamId::from(fields.get("paramsId")?.as_u32()?);
    let start_time = fields.get("startTime").and_then(ArgValue::as_f32).map(BuffStartTime);
    let duration = fields.get("duration")?.as_f32().filter(|duration| duration.is_finite())?;
    let duration = (duration >= 0.0).then(|| Seconds::new(duration));

    Some(ShipBuff { params_id, start_time, applied_at: clock, duration })
}

/// Apply a positional list update with the slice semantics of the BigWorld
/// array it mirrors: `SetRange` is `list[start:stop] = values`, `RemoveRange`
/// is `del list[start:stop]`, and out-of-range bounds clamp to the list.
/// Returns the entries the update took out of the list.
fn apply_list_update<T>(
    list: &mut Vec<Option<T>>,
    action: &UpdateAction<'_>,
    mut parse: impl FnMut(&ArgValue<'_>) -> Option<T>,
) -> Vec<Option<T>> {
    match action {
        UpdateAction::SetRange { start, stop, values } => {
            let start = (*start).min(list.len());
            let stop = (*stop).clamp(start, list.len());
            let values: Vec<Option<T>> = values.iter().map(&mut parse).collect();
            list.splice(start..stop, values).collect()
        }
        UpdateAction::RemoveRange { start, stop } => {
            let start = (*start).min(list.len());
            let stop = (*stop).clamp(start, list.len());
            list.drain(start..stop).collect()
        }
        UpdateAction::SetElement { index, value } => {
            let len = list.len();
            match list.get_mut(*index) {
                Some(entry) => vec![std::mem::replace(entry, parse(value))],
                None => {
                    warn!("buffItems element {index} is past the end of a list of {len}");
                    Vec::new()
                }
            }
        }
        UpdateAction::SetKey { key, .. } => {
            warn!("unexpected key update {key} on buffItems");
            Vec::new()
        }
    }
}

fn as_dict<'a, 'b>(value: &'a ArgValue<'b>) -> Option<&'a HashMap<&'b str, ArgValue<'b>>> {
    match value {
        ArgValue::FixedDict(d) => Some(d),
        ArgValue::NullableFixedDict(Some(d)) => Some(d),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_int(value: &ArgValue<'_>) -> Option<i32> {
        value.as_i32()
    }

    fn apply(list: &[i32], action: UpdateAction<'_>) -> Vec<Option<i32>> {
        let mut list: Vec<Option<i32>> = list.iter().copied().map(Some).collect();
        apply_list_update(&mut list, &action, parse_int);
        list
    }

    #[test]
    fn updates_return_what_they_took_out() {
        let mut list = vec![Some(1), Some(2), Some(3)];
        let replaced =
            apply_list_update(&mut list, &UpdateAction::SetRange { start: 1, stop: 2, values: ints(&[8]) }, parse_int);
        let removed = apply_list_update(&mut list, &UpdateAction::RemoveRange { start: 0, stop: 1 }, parse_int);
        let overwritten =
            apply_list_update(&mut list, &UpdateAction::SetElement { index: 1, value: ArgValue::Int32(4) }, parse_int);

        assert_eq!((replaced, removed, overwritten), (vec![Some(2)], vec![Some(1)], vec![Some(3)]));
        assert_eq!(list, vec![Some(8), Some(4)]);
    }

    fn ints(values: &[i32]) -> Vec<ArgValue<'static>> {
        values.iter().copied().map(ArgValue::Int32).collect()
    }

    #[test]
    fn set_range_replaces_the_slice() {
        // Python: [1, 2, 3][0:0] = [9] inserts; [1:2] = [8, 7] replaces one with two.
        assert_eq!(
            apply(&[1, 2, 3], UpdateAction::SetRange { start: 0, stop: 0, values: ints(&[9]) }),
            vec![Some(9), Some(1), Some(2), Some(3)]
        );
        assert_eq!(
            apply(&[1, 2, 3], UpdateAction::SetRange { start: 1, stop: 2, values: ints(&[8, 7]) }),
            vec![Some(1), Some(8), Some(7), Some(3)]
        );
        // Bounds past the end append; a stop before the start inserts.
        assert_eq!(
            apply(&[1], UpdateAction::SetRange { start: 5, stop: 9, values: ints(&[4]) }),
            vec![Some(1), Some(4)]
        );
        assert_eq!(
            apply(&[1, 2], UpdateAction::SetRange { start: 1, stop: 0, values: ints(&[5]) }),
            vec![Some(1), Some(5), Some(2)]
        );
    }

    #[test]
    fn remove_range_and_set_element_follow_python_slices() {
        assert_eq!(apply(&[1, 2, 3], UpdateAction::RemoveRange { start: 0, stop: 1 }), vec![Some(2), Some(3)]);
        assert_eq!(apply(&[1, 2, 3], UpdateAction::RemoveRange { start: 1, stop: 9 }), vec![Some(1)]);
        assert_eq!(apply(&[1, 2], UpdateAction::RemoveRange { start: 4, stop: 6 }), vec![Some(1), Some(2)]);
        assert_eq!(
            apply(&[1, 2], UpdateAction::SetElement { index: 1, value: ArgValue::Int32(6) }),
            vec![Some(1), Some(6)]
        );
        assert_eq!(
            apply(&[1, 2], UpdateAction::SetElement { index: 2, value: ArgValue::Int32(6) }),
            vec![Some(1), Some(2)]
        );
    }

    /// An entry that cannot be read keeps its place, so the next positional
    /// update removes the entry it names rather than its neighbor.
    #[test]
    fn unreadable_entry_keeps_its_place() {
        let mut list = vec![Some(1)];
        let values = vec![ArgValue::Float32(0.5), ArgValue::Int32(3)];
        apply_list_update(&mut list, &UpdateAction::SetRange { start: 0, stop: 0, values }, parse_int);
        apply_list_update(&mut list, &UpdateAction::RemoveRange { start: 0, stop: 1 }, parse_int);

        assert_eq!(list, vec![Some(3), Some(1)]);
    }

    #[test]
    fn negative_duration_is_unlimited() {
        let item = |duration: f32| {
            ArgValue::FixedDict(HashMap::from([
                ("paramsId", ArgValue::Uint32(3340355504)),
                ("duration", ArgValue::Float32(duration)),
                ("startTime", ArgValue::Float32(0.0)),
            ]))
        };
        let clock = GameClock(265.54);

        let timed = parse_buff_item(&item(50.0), clock).expect("a timed buff");
        let unlimited = parse_buff_item(&item(-1.0), clock).expect("an unlimited buff");

        assert_eq!(timed.params_id, GameParamId::from(3340355504u32));
        assert_eq!(timed.ends_at(), Some(GameClock(265.54 + 50.0)));
        assert_eq!(unlimited.duration, None);
        assert_eq!(parse_buff_item(&item(f32::NAN), clock), None);
    }

    fn buff_item(params_id: u32, start_time: f32, duration: f32) -> ArgValue<'static> {
        ArgValue::FixedDict(HashMap::from([
            ("paramsId", ArgValue::Uint32(params_id)),
            ("startTime", ArgValue::Float32(start_time)),
            ("duration", ArgValue::Float32(duration)),
        ]))
    }

    fn vehicle_world(id: EntityId) -> World {
        let mut world = World::new();
        world.insert_resource(EntityIndex::default());
        let entity = world.spawn(Vehicle).id();
        world.resource_mut::<EntityIndex>().insert(id, entity);
        world
    }

    fn create_props(items: Vec<ArgValue<'static>>) -> HashMap<&'static str, ArgValue<'static>> {
        let buffs = ArgValue::FixedDict(HashMap::from([("buffItems", ArgValue::Array(items))]));
        HashMap::from([("state", ArgValue::FixedDict(HashMap::from([("buffs", buffs)])))])
    }

    fn update(id: EntityId, action: UpdateAction<'static>) -> PropertyUpdatePacket<'static> {
        PropertyUpdatePacket {
            entity_id: id,
            property: "state",
            update_cmd: wows_replays::nested_property_path::PropertyNesting {
                levels: vec![PropertyNestLevel::DictKey("buffs"), PropertyNestLevel::DictKey("buffItems")],
                action,
            },
        }
    }

    fn history(world: &World, id: EntityId) -> Vec<(u64, f32, Option<f32>)> {
        let entity = world.resource::<EntityIndex>().get(id).expect("indexed");
        let buffs = world.entity(entity).get::<ShipBuffs>().expect("has buffs");
        buffs
            .history()
            .iter()
            .map(|record| (record.buff.params_id.raw(), record.buff.applied_at.0, record.removed_at.map(|at| at.0)))
            .collect()
    }

    /// Two recordings of one battle both receive the server's list updates.
    /// Only the recording that owns the list is followed until the vehicle
    /// leaves its view; then the other takes over.
    #[test]
    fn one_recording_owns_a_merged_buff_list() {
        let id = EntityId::from(9u32);
        let mut world = vehicle_world(id);
        let primary = Perspective::PRIMARY;
        let secondary = Perspective(1);
        let add = |params_id| {
            update(id, UpdateAction::SetRange { start: 0, stop: 0, values: vec![buff_item(params_id, 5.0, 50.0)] })
        };
        let remove = || update(id, UpdateAction::RemoveRange { start: 0, stop: 1 });

        seed_ship_buffs(id, &create_props(Vec::new()), GameClock(1.0), primary, &mut world);
        handle_buff_items_update(&add(7), GameClock(10.0), primary, &mut world);
        handle_buff_items_update(&add(7), GameClock(10.1), secondary, &mut world);
        handle_buff_items_update(&remove(), GameClock(20.0), primary, &mut world);
        handle_buff_items_update(&remove(), GameClock(20.1), secondary, &mut world);
        assert_eq!(history(&world, id), vec![(7, 10.0, Some(20.0))]);

        release_ship_buffs(id, primary, &mut world);
        handle_buff_items_update(&add(8), GameClock(30.1), secondary, &mut world);
        handle_buff_items_update(&add(8), GameClock(30.0), primary, &mut world);
        assert_eq!(history(&world, id), vec![(7, 10.0, Some(20.0)), (8, 30.1, None)]);
    }

    /// A ship re-entering view lists its buffs again. The same application
    /// (params and `startTime`) keeps its record and clock; a buff applied
    /// again in the meantime is a new record and the old one is closed.
    #[test]
    fn re_entry_matches_buffs_by_application() {
        let id = EntityId::from(9u32);
        let mut world = vehicle_world(id);
        let primary = Perspective::PRIMARY;

        seed_ship_buffs(
            id,
            &create_props(vec![buff_item(7, 5.0, 50.0), buff_item(8, 6.0, 30.0)]),
            GameClock(10.0),
            primary,
            &mut world,
        );
        release_ship_buffs(id, primary, &mut world);
        seed_ship_buffs(
            id,
            &create_props(vec![buff_item(7, 5.0, 50.0), buff_item(8, 40.0, 30.0)]),
            GameClock(45.0),
            primary,
            &mut world,
        );

        assert_eq!(history(&world, id), vec![(7, 10.0, None), (8, 10.0, Some(45.0)), (8, 45.0, None)]);
    }
}
