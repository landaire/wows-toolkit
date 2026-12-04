//! The recording player's credit and experience earnings, read from the
//! private part of the resolved battle results (`privateDataList`).
//!
//! The arithmetic follows the client's `calculateTotalRewards`, which builds
//! the "Credits and XP" tab of the post-battle window from the same data, so
//! the figures match what the game showed for the battle. The modifier groups
//! and premium type ids come from the constants as an [`EconomicsLayout`].

use serde_json::Value;
use wowsunpack::game_params::types::Credits;
use wowsunpack::game_params::types::Doubloons;
use wowsunpack::game_params::types::Experience;

/// A credit balance that can fall below zero, such as the net result of a
/// battle whose operating costs exceed its income.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct NetCredits(i64);

impl NetCredits {
    pub fn new(value: i64) -> Self {
        Self(value)
    }

    pub fn value(self) -> i64 {
        self.0
    }
}

/// The account's premium status during the battle, the server's
/// `premium_type` as `PREMIUM_TYPE` numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum PremiumAccount {
    None,
    /// Premium shared across Wargaming games, the client's `COMMON`.
    Wargaming,
    /// Premium for World of Warships alone, the client's `WOWS`.
    Warships,
}

/// Operating costs deducted after the battle. Each one is zero when the
/// player had its automatic purchase turned off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct OperatingCosts {
    /// Ship service, after any discount.
    pub service: Credits,
    /// Ammunition and consumables.
    pub resupply: Credits,
    pub camouflage: Credits,
    pub signals: Credits,
    pub economic_bonuses: Credits,
    /// Camouflage and economic bonuses bought with doubloons.
    pub doubloons: Doubloons,
}

impl OperatingCosts {
    /// Every credit cost of the battle.
    pub fn total(&self) -> Credits {
        Credits::new(
            self.service.value()
                + self.resupply.value()
                + self.camouflage.value()
                + self.signals.value()
                + self.economic_bonuses.value(),
        )
    }
}

/// Credits the battle paid and cost. Serializes with the derived
/// `battle_cost` and `net` beside the stored fields, so a reader of the JSON
/// need not repeat the arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreditEarnings {
    /// Base income from the battle, before premium and bonuses.
    pub base: Credits,
    /// Base income with the premium factor applied.
    pub battle: Credits,
    /// Credits from signals, camouflage, economic bonuses and other
    /// modifiers, on top of `battle`.
    pub bonuses: Credits,
    /// Paid for damage taken from allies.
    pub compensation: Credits,
    /// Deducted for damage dealt to allies.
    pub penalty: Credits,
    /// Credits earned: `battle`, `bonuses` and `compensation`, less
    /// `penalty`.
    pub gross: Credits,
    pub costs: OperatingCosts,
}

impl CreditEarnings {
    /// Every credit cost of the battle.
    pub fn battle_cost(&self) -> Credits {
        self.costs.total()
    }

    /// Credits earned less the battle's costs.
    pub fn net(&self) -> NetCredits {
        let gross = i64::try_from(self.gross.value()).expect("gross credits fit an i64");
        let cost = i64::try_from(self.battle_cost().value()).expect("battle cost fits an i64");
        NetCredits::new(gross - cost)
    }
}

impl serde::Serialize for CreditEarnings {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;

        let mut s = serializer.serialize_struct("CreditEarnings", 9)?;
        s.serialize_field("base", &self.base)?;
        s.serialize_field("battle", &self.battle)?;
        s.serialize_field("bonuses", &self.bonuses)?;
        s.serialize_field("compensation", &self.compensation)?;
        s.serialize_field("penalty", &self.penalty)?;
        s.serialize_field("gross", &self.gross)?;
        s.serialize_field("costs", &self.costs)?;
        s.serialize_field("battle_cost", &self.battle_cost())?;
        s.serialize_field("net", &self.net())?;
        s.end()
    }
}

/// Experience the battle paid, with premium and bonuses applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ExperienceEarnings {
    /// Base experience, before premium and bonuses.
    pub base: Experience,
    pub ship: Experience,
    /// `None` when the battle type pays no free experience.
    pub free: Option<Experience>,
    /// `None` when the battle type pays no commander experience.
    pub commander: Option<Experience>,
}

/// The recording player's economic result for the battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Economics {
    pub premium: PremiumAccount,
    /// `None` when the battle type pays no credits, such as a training room.
    pub credits: Option<CreditEarnings>,
    /// `None` when the battle type pays no experience.
    pub experience: Option<ExperienceEarnings>,
}

/// The client constants that shape the private economic results beyond the
/// field lists `resolve_battle_results` applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EconomicsLayout<'a> {
    /// `REWARD_MODIFIER_TYPES.RANGE`, the modifier groups within each
    /// `subtotal_economics` currency.
    modifier_groups: Vec<&'a str>,
    /// `PREMIUM_TYPE`.
    premium_types: PremiumTypeIds,
}

impl<'a> EconomicsLayout<'a> {
    /// Reads the layout from `constants.json`.
    pub fn from_constants(constants: &'a Value) -> Result<Self, EconomicsLayoutError> {
        const MODIFIER_TYPES_KEY: &str = "REWARD_MODIFIER_TYPES";
        const PREMIUM_TYPE_KEY: &str = "PREMIUM_TYPE";

        let modifier_groups = match constants.get(MODIFIER_TYPES_KEY) {
            Some(types) => Self::parse_modifier_groups(types)
                .ok_or(EconomicsLayoutError::MalformedKey { key: MODIFIER_TYPES_KEY })?,
            // Published constants omit the key. Every build through 15.11 has these groups.
            None => vec!["base", "mod", "sse"],
        };

        let premium_types = match constants.get(PREMIUM_TYPE_KEY) {
            Some(types) => {
                PremiumTypeIds::parse(types).ok_or(EconomicsLayoutError::MalformedKey { key: PREMIUM_TYPE_KEY })?
            }
            // Published constants omit the key. Every build through 15.11 numbers them so.
            None => PremiumTypeIds { none: 0, common: 1, wows: 2 },
        };

        Ok(Self { modifier_groups, premium_types })
    }

    fn parse_modifier_groups(types: &'a Value) -> Option<Vec<&'a str>> {
        types.get("RANGE")?.as_array()?.iter().map(Value::as_str).collect()
    }
}

/// Why the constants yield no [`EconomicsLayout`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EconomicsLayoutError {
    #[error("constants key {key} is malformed")]
    MalformedKey { key: &'static str },
}

/// The server's `premium_type` id of each account status, the client's
/// `PREMIUM_TYPE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PremiumTypeIds {
    none: i64,
    common: i64,
    wows: i64,
}

impl PremiumTypeIds {
    fn parse(types: &Value) -> Option<Self> {
        let id = |name: &str| types.get(name)?.as_i64();
        let ids = Self { none: id("NONE")?, common: id("COMMON")?, wows: id("WOWS")? };

        // Two statuses sharing an id would leave `premium_type` ambiguous.
        (ids.none != ids.common && ids.none != ids.wows && ids.common != ids.wows).then_some(ids)
    }

    fn account(&self, id: i64) -> Option<PremiumAccount> {
        if id == self.none {
            Some(PremiumAccount::None)
        } else if id == self.common {
            Some(PremiumAccount::Wargaming)
        } else if id == self.wows {
            Some(PremiumAccount::Warships)
        } else {
            None
        }
    }
}

/// One factor entry of a `subtotal_economics` group, the server's
/// `[name, factor, applied, value]`.
struct RewardModifier {
    /// Added fraction of the battle amount, `0.5` for +50%. Zero for a
    /// modifier that adds a fixed amount instead.
    factor: f64,
    /// The fixed amount, read when `factor` is zero.
    value: i64,
}

impl RewardModifier {
    fn parse(item: &Value) -> Option<Self> {
        let item = item.as_array()?;
        Some(Self { factor: item.get(1)?.as_f64()?, value: bounded(item.get(3)?.as_i64()?)? })
    }

    /// What the modifier adds to `battle_amount`. `None` when that is out of
    /// bounds.
    fn amount(&self, battle_amount: i64) -> Option<i64> {
        if self.factor != 0.0 { ceil(self.factor * battle_amount as f64) } else { Some(self.value) }
    }
}

/// The modifiers of one `subtotal_economics` currency.
struct Subtotal {
    modifiers: Vec<RewardModifier>,
}

impl Subtotal {
    /// Reads every modifier of the layout's `modifier_groups`. `None` when a
    /// group is missing, as the client subscripts each group directly.
    fn parse(group: &Value, modifier_groups: &[&str]) -> Option<Self> {
        let mut modifiers = Vec::new();
        for kind in modifier_groups {
            for item in group.get(*kind)?.as_array()? {
                modifiers.push(RewardModifier::parse(item)?);
            }
        }
        Some(Self { modifiers })
    }

    fn sum(&self, battle_amount: i64) -> Option<i64> {
        self.modifiers.iter().try_fold(0i64, |sum, modifier| sum.checked_add(modifier.amount(battle_amount)?))
    }
}

/// The largest amount the economics accept, far above any real battle. Every
/// amount read or derived is held within it, so the few sums and differences
/// taken of them cannot overflow.
const MAX_AMOUNT: i64 = 1 << 40;

/// `value` when it lies within `MAX_AMOUNT` either side of zero.
fn bounded(value: i64) -> Option<i64> {
    (value.unsigned_abs() <= MAX_AMOUNT as u64).then_some(value)
}

/// The client's `ceilMe`. `None` for a result out of bounds.
fn ceil(value: f64) -> Option<i64> {
    let value = value.ceil();
    (value.is_finite() && value.abs() <= MAX_AMOUNT as f64).then_some(value as i64)
}

/// The client's `applyAogasAndPenalty`. `penalty` is negative or zero.
fn apply_aogas_and_penalty(value: i64, aogas_factor: f64, penalty: i64) -> Option<i64> {
    Some(0.max(ceil(value as f64 * aogas_factor + penalty as f64)?))
}

fn non_negative(value: i64) -> Option<u64> {
    u64::try_from(value).ok()
}

/// The private results' economic fields, as `resolve_battle_results` names
/// them.
struct PrivateEconomics<'a> {
    init: &'a Value,
    common: &'a Value,
    subtotal: &'a Value,
    modifier_groups: &'a [&'a str],
}

impl<'a> PrivateEconomics<'a> {
    fn of(private: &'a Value, modifier_groups: &'a [&'a str]) -> Option<Self> {
        Some(Self {
            init: private.get("init_economics").filter(|v| v.is_object())?,
            common: private.get("common_economics").filter(|v| v.is_object())?,
            subtotal: private.get("subtotal_economics").filter(|v| v.is_object())?,
            modifier_groups,
        })
    }

    fn init_i64(&self, key: &str) -> Option<i64> {
        bounded(self.init.get(key)?.as_i64()?)
    }

    fn common_i64(&self, key: &str) -> Option<i64> {
        bounded(self.common.get(key)?.as_i64()?)
    }

    fn common_f64(&self, key: &str) -> Option<f64> {
        self.common.get(key)?.as_f64()
    }

    fn common_bool(&self, key: &str) -> Option<bool> {
        self.common.get(key)?.as_bool()
    }

    fn subtotal(&self, currency: &str) -> Option<Subtotal> {
        Subtotal::parse(self.subtotal.get(currency)?, self.modifier_groups)
    }

    /// The premium factor for credits (`premium_credits_factor`) or
    /// experience (`premium_exp_factor`), the client's `getPremCRFactor` and
    /// `getPremXPFactor`.
    fn premium_factor(&self, premium: PremiumAccount, currency: &str) -> Option<f64> {
        match premium {
            PremiumAccount::None => Some(1.0),
            PremiumAccount::Wargaming => self.common_f64(&format!("premium_{currency}_factor")),
            PremiumAccount::Warships => self.common_f64(&format!("wows_premium_{currency}_factor")),
        }
    }

    /// The cost of an automatic purchase, zero when its `applied` flag is off.
    fn cost(&self, key: &str, applied_flag: &str) -> Option<u64> {
        let cost = non_negative(self.common_i64(key)?)?;
        Some(if self.common_bool(applied_flag)? { cost } else { 0 })
    }

    fn credits(&self, premium: PremiumAccount, aogas_factor: f64) -> Option<Option<CreditEarnings>> {
        if !self.common_bool("credits_enabled")? {
            return Some(None);
        }

        let base = self.init_i64("credits")?;
        let compensation = self.init_i64("credits_compensation")?;
        let penalty = self.init_i64("credits_penalty")?;

        let battle = ceil(base as f64 * self.premium_factor(premium, "credits")?)?;
        let bonuses = bounded(self.subtotal("credits")?.sum(battle)?)?;
        let gross = apply_aogas_and_penalty(battle + compensation + bonuses, aogas_factor, -penalty)?;

        let costs = OperatingCosts {
            service: Credits::new(self.cost("auto_repair_credits", "serve_applied")?),
            resupply: Credits::new(self.cost("auto_load_credits", "serve_applied")?),
            camouflage: Credits::new(self.cost("auto_camo_credits", "camo_applied")?),
            signals: Credits::new(self.cost("auto_signals_credits", "signals_applied")?),
            economic_bonuses: Credits::new(self.cost("auto_boost_credits", "boost_applied")?),
            doubloons: Doubloons::new(
                self.cost("auto_camo_gold", "camo_applied")? + self.cost("auto_boost_gold", "boost_applied")?,
            ),
        };

        Some(Some(CreditEarnings {
            base: Credits::new(non_negative(base)?),
            battle: Credits::new(non_negative(battle)?),
            bonuses: Credits::new(non_negative(bonuses)?),
            compensation: Credits::new(non_negative(compensation)?),
            penalty: Credits::new(non_negative(penalty)?),
            gross: Credits::new(non_negative(gross)?),
            costs,
        }))
    }

    fn experience(&self, premium: PremiumAccount, aogas_factor: f64) -> Option<Option<ExperienceEarnings>> {
        if !self.common_bool("exp_enabled")? {
            return Some(None);
        }

        let base = self.init_i64("exp")?;
        let penalty = -self.init_i64("exp_penalty")?;
        let battle = ceil(base as f64 * self.premium_factor(premium, "exp")?)?;
        let ship =
            apply_aogas_and_penalty(battle + bounded(self.subtotal("ship_exp")?.sum(battle)?)?, aogas_factor, penalty)?;

        let free = if self.common_bool("free_exp_enabled")? {
            let battle_free = ceil(
                apply_aogas_and_penalty(battle, aogas_factor, penalty)? as f64 * self.common_f64("free_exp_factor")?,
            )?;
            let bonuses = bounded(self.subtotal("free_exp")?.sum(battle_free)?)?;
            let free = apply_aogas_and_penalty(battle_free + bonuses, aogas_factor, 0)?;
            Some(Experience::new(non_negative(free)?))
        } else {
            None
        };

        let commander = if self.common_bool("crew_exp_enabled")? {
            let bonuses = bounded(self.subtotal("crew_exp")?.sum(battle)?)?;
            let commander = apply_aogas_and_penalty(battle + bonuses, aogas_factor, penalty)?;
            Some(Experience::new(non_negative(commander)?))
        } else {
            None
        };

        Some(Some(ExperienceEarnings {
            base: Experience::new(non_negative(base)?),
            ship: Experience::new(non_negative(ship)?),
            free,
            commander,
        }))
    }
}

impl Economics {
    /// Reads the economics from the resolved `privateDataList` object. `None`
    /// when the results carry no private part, on a build whose constants do
    /// not name its economic fields, or when a field is malformed.
    pub fn from_private_results(private: &Value, layout: &EconomicsLayout<'_>) -> Option<Self> {
        let economics = PrivateEconomics::of(private, &layout.modifier_groups)?;

        let raw_premium = private.get("premium_type")?.as_i64()?;
        let Some(premium) = layout.premium_types.account(raw_premium) else {
            tracing::warn!("battle results name an unknown premium type {raw_premium}");
            return None;
        };

        // Reduced income for a player who played too long, by local law.
        let aogas_factor = economics.common_f64("aogas_factor")?;

        Some(Self {
            premium,
            credits: economics.credits(premium, aogas_factor)?,
            experience: economics.experience(premium, aogas_factor)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The economics layout keys of build 13533378's constants.
    fn build_constants() -> Value {
        json!({
            "REWARD_MODIFIER_TYPES": {"BASE_SSE": "base", "RANGE": ["base", "mod", "sse"], "MODIFIERS": "mod", "SSE_TASK": "sse"},
            "PREMIUM_TYPE": {"NONE": 0, "COMMON": 1, "WOWS": 2}
        })
    }

    fn economics_with(private: &Value, constants: &Value) -> Option<Economics> {
        Economics::from_private_results(private, &EconomicsLayout::from_constants(constants).expect("layout parses"))
    }

    fn economics(private: &Value) -> Option<Economics> {
        economics_with(private, &build_constants())
    }

    /// A resolved `privateDataList` from a build 13533378 battle, trimmed to the
    /// fields the economics read.
    fn private_results(premium_type: i64) -> Value {
        json!({
            "premium_type": premium_type,
            "init_economics": {
                "credits": 309633, "credits_penalty": 0, "exp_penalty": 0, "exp": 1822, "credits_compensation": 0
            },
            "common_economics": {
                "auto_repair_credits": 51000, "auto_repair_factor": 0.85,
                "auto_load_credits": 12490,
                "auto_camo_credits": 0, "auto_camo_gold": 0,
                "auto_signals_credits": 168000,
                "auto_boost_credits": 0, "auto_boost_gold": 0,
                "ship_service_enabled": true, "credits_enabled": true, "exp_enabled": true,
                "crew_exp_enabled": true, "free_exp_enabled": true,
                "free_exp_factor": 0.1,
                "premium_credits_factor": 1.5, "premium_exp_factor": 1.5,
                "wows_premium_credits_factor": 1.5, "wows_premium_exp_factor": 1.65,
                "camo_applied": true, "signals_applied": true, "boost_applied": true, "serve_applied": true,
                "aogas_factor": 1.0
            },
            "subtotal_economics": {
                "elite_exp": { "sse": [], "base": [], "mod": [] },
                "free_exp": {
                    "sse": [],
                    "base": [["FIRST_WIN", 0.5, true, 0], ["CLAN_SUPPLY_BONUS", 0.5, true, 0]],
                    "mod": [[4284870576u64, 1.0, true, 0]]
                },
                "ship_exp": {
                    "sse": [],
                    "base": [["FIRST_WIN", 0.5, true, 0], ["CLAN_SUPPLY_BONUS", 0.05, true, 0]],
                    "mod": [[4284870576u64, 1.0, true, 0]]
                },
                "credits": { "sse": [], "base": [], "mod": [[4284870576u64, 0.1, true, 0]] },
                "crew_exp": {
                    "sse": [],
                    "base": [["FIRST_WIN", 0.5, true, 0], ["CLAN_SUPPLY_BONUS", 0.15, true, 0]],
                    "mod": [[4284870576u64, 1.0, true, 0]]
                },
                "acc_level": { "sse": [], "base": [], "mod": [] }
            }
        })
    }

    #[test]
    fn warships_premium_battle_matches_the_client_arithmetic() {
        let economics = economics(&private_results(2)).expect("economics parse");
        let credits = economics.credits.expect("the battle pays credits");
        let experience = economics.experience.expect("the battle pays experience");

        assert_eq!(economics.premium, PremiumAccount::Warships);
        assert_eq!(credits.battle, Credits::new(464450));
        assert_eq!(credits.bonuses, Credits::new(46445));
        assert_eq!(credits.gross, Credits::new(510895));
        assert_eq!(credits.battle_cost(), Credits::new(231490));
        assert_eq!(credits.net(), NetCredits::new(279405));
        assert_eq!(experience.ship, Experience::new(7669));
        assert_eq!(experience.free, Some(Experience::new(904)));
        assert_eq!(experience.commander, Some(Experience::new(7970)));
    }

    #[test]
    fn costs_exceeding_income_give_negative_net_credits() {
        let mut private = private_results(0);
        private["init_economics"]["credits"] = json!(1000);

        let credits = economics(&private).unwrap().credits.unwrap();

        assert_eq!(credits.gross, Credits::new(1100));
        assert_eq!(credits.net(), NetCredits::new(1100 - 231490));
    }

    #[test]
    fn purchases_turned_off_cost_nothing() {
        let mut private = private_results(2);
        private["common_economics"]["signals_applied"] = json!(false);

        let credits = economics(&private).unwrap().credits.unwrap();

        assert_eq!(credits.costs.signals, Credits::new(0));
        assert_eq!(credits.battle_cost(), Credits::new(63490));
    }

    #[test]
    fn battle_without_credit_income_has_no_credit_earnings() {
        let mut private = private_results(2);
        private["common_economics"]["credits_enabled"] = json!(false);

        let economics = economics(&private).unwrap();

        assert_eq!(economics.credits, None);
        assert!(economics.experience.is_some());
    }

    #[test]
    fn amounts_beyond_any_real_battle_are_rejected() {
        let mut private = private_results(2);
        private["init_economics"]["exp_penalty"] = json!(i64::MIN);
        assert_eq!(economics(&private), None);

        let mut private = private_results(2);
        private["subtotal_economics"]["credits"]["mod"] = json!([[1, 1e300, true, 0]]);
        assert_eq!(economics(&private), None);
    }

    #[test]
    fn serializes_with_the_derived_credit_totals() {
        let economics = economics(&private_results(2)).unwrap();

        assert_eq!(
            serde_json::to_value(economics).unwrap(),
            json!({
                "premium": "Warships",
                "credits": {
                    "base": 309633, "battle": 464450, "bonuses": 46445, "compensation": 0, "penalty": 0,
                    "gross": 510895,
                    "costs": {
                        "service": 51000, "resupply": 12490, "camouflage": 0, "signals": 168000,
                        "economic_bonuses": 0, "doubloons": 0
                    },
                    "battle_cost": 231490,
                    "net": 279405
                },
                "experience": { "base": 1822, "ship": 7669, "free": 904, "commander": 7970 }
            })
        );
    }

    #[test]
    fn constants_without_layout_keys_read_like_build_13533378() {
        for premium_type in 0..=2 {
            let private = private_results(premium_type);
            assert_eq!(economics_with(&private, &json!({})), economics(&private));
        }
    }

    #[test]
    fn premium_type_ids_follow_the_constants() {
        let mut constants = build_constants();
        constants["PREMIUM_TYPE"] = json!({"NONE": 0, "COMMON": 2, "WOWS": 1});

        let wargaming = economics_with(&private_results(2), &constants).unwrap();
        assert_eq!(wargaming.premium, PremiumAccount::Wargaming);
        assert_eq!(wargaming.experience.unwrap().ship, Experience::new(6970));

        let warships = economics_with(&private_results(1), &constants).unwrap();
        assert_eq!(warships.premium, PremiumAccount::Warships);
        assert_eq!(warships.experience.unwrap().ship, Experience::new(7669));
    }

    #[test]
    fn modifier_groups_follow_the_constants() {
        let mut constants = build_constants();
        constants["REWARD_MODIFIER_TYPES"]["RANGE"] = json!(["sse", "base"]);

        let credits = economics_with(&private_results(2), &constants).unwrap().credits.unwrap();
        assert_eq!(credits.bonuses, Credits::new(0));
        assert_eq!(credits.gross, Credits::new(464450));

        // A group the results lack leaves the subtotal unreadable.
        constants["REWARD_MODIFIER_TYPES"]["RANGE"] = json!(["base", "mod", "sse", "bonus"]);
        assert_eq!(economics_with(&private_results(2), &constants), None);
    }

    #[test]
    fn malformed_layout_keys_are_rejected() {
        let modifier_types = EconomicsLayoutError::MalformedKey { key: "REWARD_MODIFIER_TYPES" };
        let premium_type = EconomicsLayoutError::MalformedKey { key: "PREMIUM_TYPE" };
        let cases = [
            (json!({"REWARD_MODIFIER_TYPES": "base"}), modifier_types),
            (json!({"REWARD_MODIFIER_TYPES": {"BASE_SSE": "base"}}), modifier_types),
            (json!({"REWARD_MODIFIER_TYPES": {"RANGE": ["base", 1, "sse"]}}), modifier_types),
            (json!({"PREMIUM_TYPE": [0, 1, 2]}), premium_type),
            (json!({"PREMIUM_TYPE": {"NONE": 0, "COMMON": 1}}), premium_type),
            (json!({"PREMIUM_TYPE": {"NONE": 0, "COMMON": "1", "WOWS": 2}}), premium_type),
            (json!({"PREMIUM_TYPE": {"NONE": 0, "COMMON": 1, "WOWS": 1}}), premium_type),
        ];

        for (constants, error) in cases {
            assert_eq!(EconomicsLayout::from_constants(&constants), Err(error), "{constants}");
        }
    }

    #[test]
    fn unknown_premium_type_yields_no_economics() {
        assert_eq!(economics(&private_results(3)), None);
    }
}
