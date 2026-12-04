//! The match header's figures: the recording player's stat tiles, counted up once per tab, and the
//! team damage split.

use landaire_ui::CountFormat;
use landaire_ui::CountUpProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_replay_insights::battle_report::CreditEarnings;
use wows_replay_insights::battle_report::Economics;
use wows_replay_insights::battle_report::ExperienceEarnings;
use wows_replay_insights::battle_report::PremiumAccount;
use wows_replay_insights::match_contribution::MatchContributionResult;
use wows_replay_insights::personal_rating::PersonalRatingCategory;
use wows_replay_insights::personal_rating::PersonalRatingResult;
use wows_toolkit_replay_data::model::PlayerRow;
use wows_toolkit_replay_data::model::ReplayReportModel;
use wows_toolkit_replay_data::model::separate_number;
use wows_toolkit_viewmodel::personal_rating::BattleRating;
use wows_toolkit_viewmodel::rating_breakdown::MatchContributionWithheld;
use wt_translations::t;
use zgui::component;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;

use crate::tabs::replays::rating_hover::RatedFigure;
use crate::tabs::replays::rating_hover::with_rating_hover;
use crate::theme::rating_band_name;

/// The PR tile's test id.
pub const PR_TILE_ID: &str = "replay-personal-rating-badge";

/// The MC tile's test id.
pub const BI_TILE_ID: &str = "replay-battle-impact-badge";

/// The Net Credits tile's test id.
pub const NET_CREDITS_TILE_ID: &str = "replay-net-credits-tile";

/// The PR tile's spoken text.
pub fn personal_rating_label(rating: &PersonalRatingResult) -> String {
    format!("PR: {:.0} ({})", rating.pr, rating.category.name())
}

/// The MC tile's spoken text, in the PR tile's form.
pub fn match_contribution_label(rating: &MatchContributionResult) -> String {
    format!("MC: {:.0} ({})", rating.mc, rating.category.name())
}

/// The recording player's own figures, read once from the parsed model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnFigures {
    damage: Option<u64>,
    base_xp: Option<i64>,
    kills: Option<i64>,
    economics: Option<Economics>,
}

impl OwnFigures {
    /// `None` when the replay carries no row for the recording player.
    pub fn from_model(model: &ReplayReportModel) -> Option<Self> {
        let row = model.rows.iter().find(|row| row.is_self)?;
        Some(Self { damage: row.actual_damage, base_xp: row.base_xp, kills: row.kills, economics: model.economics })
    }
}

/// Each side's share of the damage dealt, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DamageShares {
    pub allies: f32,
    pub enemies: f32,
}

impl DamageShares {
    /// `None` when neither side dealt any, which has no proportion to draw.
    pub fn new(allies: u64, enemies: u64) -> Option<Self> {
        let total = u128::from(allies) + u128::from(enemies);
        if total == 0 {
            return None;
        }
        let allies = (allies as f64 / total as f64) as f32;
        Some(Self { allies, enemies: 1.0 - allies })
    }
}

/// Each team's total damage from the results, allies first. A row without results adds nothing.
pub fn team_damage(rows: &[PlayerRow]) -> (u64, u64) {
    rows.iter().fold((0, 0), |(allies, enemies), row| {
        let dealt = row.actual_damage.unwrap_or(0);
        if row.relation.is_enemy() { (allies, enemies + dealt) } else { (allies + dealt, enemies) }
    })
}

/// The CSS colour a PR band's text is drawn in: the theme's `--wt-pr-<band>-text`.
fn tier_color(category: PersonalRatingCategory) -> String {
    format!("var(--wt-pr-{}-text)", rating_band_name(category))
}

/// The recording player's figures, Personal Rating and Match Contribution as tiles, counted up from
/// nothing when `counting`. A figure the replay does not carry has no tile; an unrated battle's
/// rating tiles are a dash that says why.
#[component]
pub fn StatTiles(
    own: Option<OwnFigures>,
    rating: Option<BattleRating>,
    match_contribution: Option<MatchContributionResult>,
    match_contribution_withheld: Option<MatchContributionWithheld>,
    counting: bool,
) -> impl IntoView {
    let from = counting.then_some(0.0);
    let mut tiles: Vec<AnyView> = Vec::new();
    if let Some(own) = own {
        // A battle type that pays no credits has no net to show.
        if let Some(Economics { premium, credits: Some(credits), experience }) = own.economics {
            let label = t!("stat-net_credits").into_owned();
            let tile = figure_tile(NET_CREDITS_TILE_ID, label, i128::from(credits.net().value()), from);
            tiles.push(AnyView::new(view! {
                Tooltip {
                    TooltipTrigger(class = "wt-rp-tile-trigger") {{tile}}
                    TooltipContent {{economics_listing(premium, credits, experience)}}
                }
            }));
        }

        let figures = [
            ("replay-damage-tile", t!("stat-damage"), own.damage.map(i128::from)),
            ("replay-base-xp-tile", t!("ui-replay-column-base_xp"), own.base_xp.map(i128::from)),
            ("replay-kills-tile", t!("ui-replay-column-kills"), own.kills.map(i128::from)),
        ];
        for (id, label, value) in figures {
            let Some(value) = value else { continue };
            tiles.push(figure_tile(id, label.into_owned(), value, from));
        }
    }

    if let Some(BattleRating::Unrated) = rating {
        let label = t!("ui-replay-column-personal_rating").into_owned();
        let hover = t!("ui-personal_rating-unrated_hover").into_owned();
        let said = hover.clone();
        tiles.push(AnyView::new(view! {
            Tooltip {
                TooltipTrigger {
                    column(class = "wt-rp-tile", attr:data-testid = PR_TILE_ID, a11y:label = said) {
                        text(class = "wt-rp-tile__label") {{label}}
                        text(class = "wt-rp-tile__value") {"-"}
                    }
                }
                TooltipContent {{hover.clone()}}
            }
        }));
    }
    // A rated battle without a rating has no tile, as any absent figure.
    let rated = match rating {
        Some(BattleRating::Rated(rating)) => Some(rating),
        Some(BattleRating::Unrated) | None => None,
    };
    let ratings = [
        rated.map(|rating| RatingTile {
            id: PR_TILE_ID,
            name: t!("ui-replay-column-personal_rating").into_owned(),
            value: rating.pr,
            category: rating.category,
            said: personal_rating_label(&rating),
            figure: rating.breakdown.is_some().then(|| RatedFigure::Personal(rating.clone())),
        }),
        match_contribution.map(|rating| RatingTile {
            id: BI_TILE_ID,
            name: t!("ui-replay-column-match_contribution").into_owned(),
            value: rating.mc,
            category: rating.category,
            said: match_contribution_label(&rating),
            figure: Some(RatedFigure::MatchContribution(Box::new(rating))),
        }),
    ];
    for tile in ratings.into_iter().flatten() {
        let label = format!("{} - {}", tile.name, tile.category.name());
        let color = tier_color(tile.category);
        let view = AnyView::new(view! {
            column(class = "wt-rp-tile", attr:data-testid = tile.id, a11y:label = tile.said) {
                text(class = "wt-rp-tile__label") {{label}}
                CountUp(
                    value = tile.value,
                    from = from,
                    format = CountFormat::decimal(0),
                    class = "wt-rp-tile__value",
                    style:color = color
                )
            }
        });
        tiles.push(match tile.figure {
            Some(figure) => with_rating_hover(view, figure, "wt-rp-tile-trigger"),
            None => view,
        });
    }

    if match_contribution_withheld == Some(MatchContributionWithheld::UnratedBattle) {
        tiles.push(unrated_tile());
    }

    tiles
}

/// A figure's tile, counted up from `from` when given.
fn figure_tile(id: &'static str, label: String, value: i128, from: Option<f64>) -> AnyView {
    let said = separate_number(value);
    // Floored, so the count reaches the figure only as it ends.
    let format = CountFormat::new(|figure| separate_number(figure.floor() as i128));

    AnyView::new(view! {
        column(class = "wt-rp-tile", attr:data-testid = id, a11y:label = said) {
            text(class = "wt-rp-tile__label") {{label}}
            CountUp(value = value as f64, from = from, format = format, class = "wt-rp-tile__value")
        }
    })
}

/// A rating's tile before it is drawn.
struct RatingTile {
    id: &'static str,
    name: String,
    value: f64,
    category: PersonalRatingCategory,
    said: String,
    /// What the hover explains; `None` for a PR read back from storage, which kept no parts.
    figure: Option<RatedFigure>,
}

/// One line of the Net Credits hover.
struct EconomicsLine {
    label: String,
    value: String,
    /// A subtotal or total, drawn stronger than the lines it sums.
    total: bool,
}

impl EconomicsLine {
    fn new(key: &'static str, value: String) -> Self {
        Self { label: t!(key).into_owned(), value, total: false }
    }

    fn total(key: &'static str, value: String) -> Self {
        Self { total: true, ..Self::new(key, value) }
    }

    /// A deduction, written negative as the net is. `None` when nothing was deducted.
    fn deducted(key: &'static str, amount: u64) -> Option<Self> {
        (amount > 0).then(|| Self::new(key, separate_number(-i128::from(amount))))
    }
}

/// The MC tile of a battle MC does not apply to.
fn unrated_tile() -> AnyView {
    let label = t!("ui-replay-column-match_contribution").into_owned();
    let explained = MatchContributionWithheld::UnratedBattle.explanation();
    let said = explained.clone();

    AnyView::new(view! {
        Tooltip {
            TooltipTrigger(class = "wt-rp-tile-trigger") {
                column(class = "wt-rp-tile", attr:data-testid = BI_TILE_ID, a11y:label = said) {
                    text(class = "wt-rp-tile__label") {{label}}
                    text(class = "wt-rp-tile__value") {"-"}
                }
            }
            TooltipContent {
                text(class = "wt-rp-unrated-hover") {{explained.clone()}}
            }
        }
    })
}

/// The Net Credits tile's hover: the premium account, the credits earned, the battle's costs, the
/// net, and the experience paid.
fn economics_listing(
    premium: PremiumAccount,
    credits: CreditEarnings,
    experience: Option<ExperienceEarnings>,
) -> AnyView {
    let premium_name = match premium {
        PremiumAccount::None => "ui-replay-economics-premium_none",
        PremiumAccount::Wargaming => "ui-replay-economics-premium_wargaming",
        PremiumAccount::Warships => "ui-replay-economics-premium_warships",
    };
    let account = vec![EconomicsLine::new("ui-replay-economics-premium", t!(premium_name).into_owned())];

    let earned = [
        Some(EconomicsLine::new("ui-replay-economics-base_credits", separate_number(credits.base.value()))),
        Some(EconomicsLine::new("ui-replay-economics-battle_credits", separate_number(credits.battle.value()))),
        Some(EconomicsLine::new("ui-replay-economics-bonuses", separate_number(credits.bonuses.value()))),
        (credits.compensation.value() > 0).then(|| {
            EconomicsLine::new("ui-replay-economics-compensation", separate_number(credits.compensation.value()))
        }),
        EconomicsLine::deducted("ui-replay-economics-penalty", credits.penalty.value()),
        Some(EconomicsLine::total("ui-replay-economics-gross_credits", separate_number(credits.gross.value()))),
    ];

    let costs = credits.costs;
    let spent = [
        EconomicsLine::deducted("ui-replay-economics-service", costs.service.value()),
        EconomicsLine::deducted("ui-replay-economics-resupply", costs.resupply.value()),
        EconomicsLine::deducted("ui-replay-economics-camouflage", costs.camouflage.value()),
        EconomicsLine::deducted("ui-replay-economics-signals", costs.signals.value()),
        EconomicsLine::deducted("ui-replay-economics-economic_bonuses", costs.economic_bonuses.value()),
        EconomicsLine::deducted("ui-replay-economics-doubloons", costs.doubloons.value()),
        Some(EconomicsLine::total(
            "ui-replay-economics-battle_cost",
            separate_number(-i128::from(credits.battle_cost().value())),
        )),
    ];

    let net = vec![EconomicsLine::total("ui-replay-economics-net_credits", separate_number(credits.net().value()))];

    let paid = experience.map(|experience| {
        [
            Some(EconomicsLine::new("ui-replay-economics-base_xp", separate_number(experience.base.value()))),
            Some(EconomicsLine::new("ui-replay-economics-ship_xp", separate_number(experience.ship.value()))),
            experience
                .free
                .map(|free| EconomicsLine::new("ui-replay-economics-free_xp", separate_number(free.value()))),
            experience.commander.map(|commander| {
                EconomicsLine::new("ui-replay-economics-commander_xp", separate_number(commander.value()))
            }),
        ]
    });

    let groups = [
        account,
        earned.into_iter().flatten().collect(),
        spent.into_iter().flatten().collect(),
        net,
        paid.into_iter().flatten().flatten().collect(),
    ];
    let groups: Vec<AnyView> = groups
        .into_iter()
        .filter(|lines| !lines.is_empty())
        .map(|lines| {
            let lines: Vec<AnyView> = lines
                .into_iter()
                .map(|line| {
                    let total = line.total.then(String::new);
                    AnyView::new(view! {
                        row(class = "wt-rp-economics__line", attr:data-total = total) {
                            text(class = "wt-rp-economics__label") {{line.label}}
                            text(class = "wt-rp-economics__value") {{line.value}}
                        }
                    })
                })
                .collect();
            AnyView::new(view! { column(class = "wt-rp-economics__group") {{lines}} })
        })
        .collect();

    AnyView::new(view! {
        column(class = "wt-rp-economics", attr:data-testid = "replay-economics-hover") {{groups}}
    })
}

/// Each side's total either side of a bar split in proportion to them, allies on the left.
#[component]
pub fn DamageSplit(allies: u64, enemies: u64) -> impl IntoView {
    let label = t!("ui-replay-team_damage").into_owned();
    let total = format!("({})", separate_number(i128::from(allies) + i128::from(enemies)));
    let shares = DamageShares::new(allies, enemies);

    view! {
        row(class = "wt-rp-split", attr:data-testid = "replay-team-damage") {
            text(class = "wt-rp-dim") {{label}}
            text(class = "wt-rp-win") {{separate_number(allies)}}
            row(class = "wt-rp-split__bar", attr:data-testid = "replay-team-damage-bar") {
                {shares.map(|shares| view! {
                    box(class = "wt-rp-split__allies", style:width = format!("{}%", shares.allies * 100.0))
                    box(class = "wt-rp-split__enemies", style:width = format!("{}%", shares.enemies * 100.0))
                })}
            }
            text(class = "wt-rp-loss") {{separate_number(enemies)}}
            text(class = "wt-rp-dim") {{total}}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DamageShares;

    /// Allies come first, and the two shares fill the bar between them.
    #[test]
    fn the_damage_split_is_proportional_and_allies_first() {
        let shares = DamageShares::new(30_000, 10_000).expect("damage was dealt");
        assert!((shares.allies - 0.75).abs() < 1e-6, "allies dealt three quarters, got {}", shares.allies);
        assert!((shares.allies + shares.enemies - 1.0).abs() < 1e-6, "the shares fill the bar");

        let shares = DamageShares::new(0, 5).expect("damage was dealt");
        assert_eq!(shares.allies, 0.0, "allies who dealt nothing have no segment");

        assert_eq!(DamageShares::new(0, 0), None, "no damage has no proportion");
    }
}
