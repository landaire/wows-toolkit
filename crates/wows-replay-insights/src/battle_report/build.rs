//! Egui-free build (loadout + skills) types and the result-only holders for
//! achievements, ribbons, and consumables.

use wows_replays::analyzer::battle_controller::Player;
use wows_replays::analyzer::battle_controller::ShipConfig;
use wows_replays::analyzer::battle_controller::Skills;
use wows_replays::analyzer::battle_controller::merged::VehicleFacts;
use wows_replays::types::EntityId;
use wows_replays::types::GameParamId;
use wowsunpack::data::Version;
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::types::GameParamProvider;
use wowsunpack::game_params::types::Param;

/// Reproduce the old "static description, else generated-from-modifiers" rule
/// against a `ParamDescription`. The generated fallback is built from
/// `Formatted` lines only, matching `generated_param_description` (which drops
/// modifiers with no settings-table entry). Unresolved lines are excluded.
fn static_or_generated(d: &wowsunpack::game_params::describe::ParamDescription) -> Option<String> {
    use wowsunpack::game_params::describe::ModifierResolution;
    d.description.clone().or_else(|| {
        let lines: Vec<&str> = d
            .modifier_descriptions
            .iter()
            .filter(|m| m.resolution == ModifierResolution::Formatted)
            .map(|m| m.text.as_str())
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    })
}

/// Information about a player's skill build.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SkillInfo {
    pub skill_points: usize,
    pub num_skills: usize,
    pub highest_tier: usize,
    pub num_tier_1_skills: usize,
}

/// A translated consumable ability.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TranslatedAbility {
    pub name: Option<String>,
    pub game_params_name: String,
}

/// A translated ship module (upgrade).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TranslatedModule {
    pub name: Option<String>,
    pub description: Option<String>,
    pub game_params_name: String,
}

/// A player's complete translated build including modules, abilities, and skills.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TranslatedBuild {
    /// Upgrade slots in slot order; `None` is an empty slot. Length is the ship's
    /// total modernization slot count.
    pub modernization_slots: Vec<Option<TranslatedModule>>,
    /// Mounted combat signal flags (game_params_name = Param::name() = icon key).
    pub signals: Vec<TranslatedModule>,
    /// Equipped tech-tree modules (hull, guns, fire control, engine, ...) from the
    /// ship-config unit slots. Populated for every replay version that carries a
    /// ship config, so old and new replays show the same loadout view.
    pub loadout: Vec<TranslatedModule>,
    pub abilities: Vec<TranslatedAbility>,
    pub captain_skills: Option<Vec<wowsunpack::game_params::skill_grid_data::SkillGridRow>>,
}

impl TranslatedBuild {
    /// The build of a player in a finished battle report.
    pub fn new(player: &Player, metadata_provider: &GameMetadataProvider, version: &Version) -> Option<Self> {
        let vehicle_entity = player.vehicle_entity()?;
        let props = vehicle_entity.props();
        Self::resolve(
            player.vehicle(),
            props.ship_config(),
            vehicle_entity.captain(),
            props.crew_modifiers_compact_params().learned_skills(),
            metadata_provider,
            version,
        )
    }

    /// The build of a ship a walk of the replay gathered `facts` for. `None` when no recording
    /// carried the ship's configuration, as for an enemy never spotted.
    pub fn from_facts(
        facts: &VehicleFacts,
        metadata_provider: &GameMetadataProvider,
        version: &Version,
    ) -> Option<Self> {
        let param = |id| <GameMetadataProvider as GameParamProvider>::game_param_by_id(metadata_provider, id);
        let ship = param(facts.ship_config.ship_params_id()?)?;
        let captain = facts.crew.params_id().and_then(param);
        Self::resolve(
            &ship,
            &facts.ship_config,
            captain.as_deref(),
            facts.crew.learned_skills(),
            metadata_provider,
            version,
        )
    }

    fn resolve(
        ship: &Param,
        config: &ShipConfig,
        captain: Option<&Param>,
        skills: &Skills,
        metadata_provider: &GameMetadataProvider,
        version: &Version,
    ) -> Option<Self> {
        let species = *ship.species()?.known()?;
        let result = Self {
            modernization_slots: {
                let slot_count = wowsunpack::game_params::types::modernization_slot_count(
                    <GameMetadataProvider as GameParamProvider>::params(metadata_provider),
                    ship,
                );
                // Without a known slot count, upgrades are listed in config order.
                let mut slots: Vec<Option<TranslatedModule>> = vec![None; slot_count.unwrap_or(0)];
                for id in config.modernization().iter().flatten() {
                    let Some(param) =
                        <GameMetadataProvider as GameParamProvider>::game_param_by_id(metadata_provider, *id)
                    else {
                        continue;
                    };
                    use wowsunpack::game_params::describe::DescribeContext;
                    let game_params_name = param.name().to_string();
                    let ctx = DescribeContext {
                        resource_loader: metadata_provider,
                        version,
                        species: Some(species),
                        param_name: None,
                    };
                    let described = param.describe(&ctx);
                    let name = described.name.clone();
                    let description = static_or_generated(&described);
                    let module = TranslatedModule { name, description, game_params_name };
                    match param.modernization().and_then(|m| m.slot()) {
                        Some(i) if (i as usize) < slots.len() => slots[i as usize] = Some(module),
                        _ => slots.push(Some(module)),
                    }
                }
                slots
            },
            signals: config
                .exteriors()
                .iter()
                .flatten()
                .filter_map(|id| <GameMetadataProvider as GameParamProvider>::game_param_by_id(metadata_provider, *id))
                .filter(|param| {
                    matches!(
                        param.species().and_then(|r| r.known()),
                        Some(wowsunpack::game_params::types::Species::Flags)
                    )
                })
                .map(|param| {
                    use wowsunpack::game_params::describe::DescribeContext;
                    let game_params_name = param.name().to_string();
                    let ctx = DescribeContext {
                        resource_loader: metadata_provider,
                        version,
                        species: Some(species),
                        param_name: None,
                    };
                    let described = param.describe(&ctx);
                    let name = described.name.clone();
                    let description = static_or_generated(&described);
                    TranslatedModule { name, description, game_params_name }
                })
                .collect(),
            loadout: config
                .units()
                .iter()
                .flatten()
                .filter_map(|id| {
                    use wowsunpack::game_params::describe::DescribeContext;
                    let param = <GameMetadataProvider as GameParamProvider>::game_param_by_id(metadata_provider, *id)?;
                    let game_params_name = param.name().to_string();
                    let ctx = DescribeContext {
                        resource_loader: metadata_provider,
                        version,
                        species: Some(species),
                        param_name: None,
                    };
                    let name = param.display_name(&ctx);

                    Some(TranslatedModule { name, description: None, game_params_name })
                })
                .collect(),
            abilities: config
                .abilities()
                .iter()
                .flatten()
                .filter_map(|id| {
                    use wowsunpack::game_params::describe::DescribeContext;
                    let param = <GameMetadataProvider as GameParamProvider>::game_param_by_id(metadata_provider, *id)?;
                    let game_params_name = param.name().to_string();
                    let ctx = DescribeContext {
                        resource_loader: metadata_provider,
                        version,
                        species: Some(species),
                        param_name: None,
                    };
                    let name = param.display_name(&ctx);

                    Some(TranslatedAbility { name, game_params_name })
                })
                .collect(),
            captain_skills: captain.and_then(|c| c.data().crew_ref()).map(|crew| {
                let learned: std::collections::HashSet<wowsunpack::game_params::types::CrewSkillType> = skills
                    .for_species(&species)
                    .iter()
                    .map(|s| wowsunpack::game_params::types::CrewSkillType::from(*s))
                    .collect();
                wowsunpack::game_params::skill_grid_data::build_skill_grid(
                    Some(crew),
                    &learned,
                    species,
                    metadata_provider,
                    version,
                )
            }),
        };

        Some(result)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct AchievementResult {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub icon_key: String,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct RibbonResult {
    pub name: String,
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub icon_key: String,
    pub is_subribbon: bool,
    pub count: u64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ConsumableResult {
    pub display_name: String,
    pub description: String,
    pub icon_key: String,
    pub charges_used: u32,
    pub total_charges: wowsunpack::game_types::ChargeCount,
    /// The ships this consumable was sent to, in the order each first received it. Empty for
    /// consumables that do not target another ship.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recipients: Vec<ConsumableRecipient>,
}

/// A ship that received a support consumable, and how many times.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ConsumableRecipient {
    /// The receiving ship's entity, which joins it back to its player. Not part of serialized
    /// output.
    #[serde(skip)]
    pub entity_id: EntityId,
    pub ship_id: GameParamId,
    /// Localized ship name. `None` when the build's translations do not name the ship.
    pub ship_name: Option<String>,
    /// The receiving player's display name, as `NormalizedPlayer::display_name` reads.
    pub player_name: String,
    pub count: u32,
}

impl ConsumableRecipient {
    /// The ship's name for display: the localized name, else the ship's `GameParams` id.
    pub fn ship_display_name(&self) -> String {
        match &self.ship_name {
            Some(name) => name.clone(),
            None => self.ship_id.to_string(),
        }
    }
}

/// A support consumable another ship sent this one: which consumable, who sent it, and how many
/// times.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ReceivedSupport {
    /// The consumable's translated title, as the caster's `ConsumableResult::display_name` reads.
    pub display_name: String,
    pub description: String,
    /// The ability's `GameParams` name, which keys its icon.
    pub icon_key: String,
    /// The caster's ship entity, which joins it back to its player. Not part of serialized output.
    #[serde(skip)]
    pub caster_entity_id: EntityId,
    pub caster_ship_id: GameParamId,
    /// Localized caster ship name. `None` when the build's translations do not name the ship.
    pub caster_ship_name: Option<String>,
    /// The caster's display name, as `NormalizedPlayer::display_name` reads.
    pub caster_player_name: String,
    pub count: u32,
}

impl ReceivedSupport {
    /// The caster ship's name for display: the localized name, else the ship's `GameParams` id.
    pub fn caster_ship_display_name(&self) -> String {
        match &self.caster_ship_name {
            Some(name) => name.clone(),
            None => self.caster_ship_id.to_string(),
        }
    }
}

/// The support consumables a ship received, one entry per consumable and caster, in the order
/// the casters appear in the roster.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(transparent)]
pub struct ReceivedSupports(Vec<ReceivedSupport>);

impl ReceivedSupports {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many support consumables were received, over every consumable and caster.
    pub fn total(&self) -> u32 {
        self.0.iter().fold(0, |total, support| total.saturating_add(support.count))
    }

    pub fn iter(&self) -> std::slice::Iter<'_, ReceivedSupport> {
        self.0.iter()
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, ReceivedSupport> {
        self.0.iter_mut()
    }

    /// Adds `support`, folding it into the entry for the same consumable and caster if there is one.
    pub(super) fn add(&mut self, support: ReceivedSupport) {
        let same = self
            .0
            .iter_mut()
            .find(|entry| entry.icon_key == support.icon_key && entry.caster_entity_id == support.caster_entity_id);
        match same {
            Some(entry) => entry.count = entry.count.saturating_add(support.count),
            None => self.0.push(support),
        }
    }
}

impl FromIterator<ReceivedSupport> for ReceivedSupports {
    /// Collects `supports`, folding entries for the same consumable and caster together.
    fn from_iter<I: IntoIterator<Item = ReceivedSupport>>(supports: I) -> Self {
        let mut received = Self::default();
        for support in supports {
            received.add(support);
        }
        received
    }
}
