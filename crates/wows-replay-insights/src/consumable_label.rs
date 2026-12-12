//! The name a consumable is shown under.

use wowsunpack::data::ResourceLoader;
use wowsunpack::game_params::translations::translate_consumable;

/// The translated title of the ability `ability_name` (its full GameParams name,
/// e.g. `PCY082_SupportMG`), else its raw `consumableType`.
pub fn consumable_display_name(ability_name: &str, consumable_type_raw: &str, loader: &dyn ResourceLoader) -> String {
    translate_consumable(ability_name, loader).unwrap_or_else(|| consumable_type_raw.to_owned())
}
