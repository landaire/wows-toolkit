//! The game art a table and its rows' detail draw.

use wows_toolkit_replay_data::columns::PlayerColorKind;
use wows_toolkit_replay_data::model::PlayerRow;
use wowsunpack::game_params::types::Species;

use crate::build_view;
use crate::game_art;
use crate::game_art::Art;
use crate::game_art::ArtKey;
use crate::game_art::ClassTone;
use crate::game_art::GameArt;

/// Every picture `row` and its detail draw.
pub fn row_keys(row: &PlayerRow) -> impl Iterator<Item = ArtKey> + '_ {
    [ArtKey::ShipClass(row.ship_class)]
        .into_iter()
        .chain(row.ship_nation.clone().map(ArtKey::NationFlag))
        .chain(row.achievements.iter().map(|achievement| ArtKey::Achievement(achievement.icon_key.clone())))
        .chain(row.ribbons.iter().map(|ribbon| match ribbon.is_subribbon {
            true => ArtKey::SubRibbon(ribbon.icon_key.clone()),
            false => ArtKey::Ribbon(ribbon.icon_key.clone()),
        }))
        .chain(row.consumables.iter().map(|consumable| ArtKey::Consumable(consumable.icon_key.clone())))
        .chain(row.supports_received.iter().map(|support| ArtKey::Consumable(support.icon_key.clone())))
        .chain(row.translated_build.iter().flat_map(build_view::art_keys))
}

/// `species`' icon tinted for `kind`, as SVG markup. Reactive.
pub(super) fn class_icon(art: GameArt, species: Species, kind: PlayerColorKind) -> Option<String> {
    match art.get(&ArtKey::ShipClass(species))? {
        Art::Vector(svg) => Some(game_art::tinted_svg(&svg, ClassTone::from(kind).rgb())),
        Art::Raster(_) => None,
    }
}

/// The `src` of `nation`'s flag. Reactive.
pub(super) fn flag(art: GameArt, nation: &str) -> Option<String> {
    art.get(&ArtKey::NationFlag(nation.to_owned()))?.url()
}
