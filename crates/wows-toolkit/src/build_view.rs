//! A player's build: their upgrades, signals, modules and captain skills, as the Replay Inspector
//! and the replay renderer show it.

use wows_replay_insights::battle_report::TranslatedBuild;
use wows_replay_insights::battle_report::TranslatedModule;
use wowsunpack::game_params::skill_grid_data::SkillGridRow;
use wowsunpack::game_params::skill_grid_data::SkillGridSkill;
use wt_translations::t;
use zgui::css;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::install_stylesheet;
use zgui_ui::SeparatorProps;

use crate::game_art::ArtKey;
use crate::game_art::GameArt;
use crate::game_icon;
use crate::game_icon::Backdrop;
use crate::game_icon::Icon;
use crate::game_icon::icon_tip;
use crate::game_icon::with_tip;

const SHEET: &str = "wt-build";

const MODULE_ICON_SIZE: f32 = 28.0;

const CSS: &str = css!(
    ".wt-build-heading {
        font-size: 12px;
        font-weight: 600;
        color: var(--wt-color-text-dim);
    }
    .wt-build-cells {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        gap: 4px;
        width: 0;
        min-width: 100%;
    }
    .wt-build-cell { display: flex; flex: none; align-items: center; }
    .wt-build-empty-slot {
        display: flex;
        align-items: center;
        justify-content: center;
        width: 32px;
        height: 32px;
        color: var(--wt-color-text-faint);
    }
    .wt-build-skills { display: flex; flex-direction: column; gap: 3px; }
    .wt-build-skills__tier { display: flex; flex-direction: row; align-items: center; gap: 4px; }
    .wt-build-skills__cost { flex: none; width: 14px; color: var(--wt-color-text-dim); }
    .wt-build-skill--unlearned { color: var(--wt-color-text-faint); }"
);

/// The styles every view here is drawn with.
pub fn install() {
    game_icon::install();
    install_stylesheet(SHEET, CSS);
}

/// Every picture the parts of `build` draw.
pub fn art_keys(build: &TranslatedBuild) -> impl Iterator<Item = ArtKey> + '_ {
    let modules =
        build.modernization_slots.iter().flatten().map(|slot| ArtKey::Modernization(slot.game_params_name.clone()));
    let signals = build.signals.iter().map(|signal| ArtKey::SignalFlag(signal.game_params_name.clone()));
    let skills = build
        .captain_skills
        .iter()
        .flatten()
        .flat_map(|tier| &tier.skills)
        .map(|skill| ArtKey::CrewSkill(skill.internal_name.clone()));

    modules.chain(signals).chain(skills)
}

/// The sections of a build, each with its heading. A build without signals has no signals section.
pub struct BuildSections {
    pub upgrades: Vec<AnyView>,
    pub signals: Vec<AnyView>,
    pub loadout: Vec<AnyView>,
    pub skills: Vec<AnyView>,
}

impl BuildSections {
    pub fn of(build: &TranslatedBuild, art: GameArt) -> Self {
        let upgrades = if build.modernization_slots.is_empty() {
            vec![text(t!("ui-replay-sections-modules_none").into_owned())]
        } else {
            vec![
                heading(t!("ui-replay-sections-modules").into_owned()),
                modernization_slots_view(&build.modernization_slots, art),
            ]
        };
        let signals = if build.signals.is_empty() {
            Vec::new()
        } else {
            vec![heading(t!("ui-replay-sections-signals").into_owned()), signals_view(&build.signals, art)]
        };
        let loadout = if build.loadout.is_empty() {
            vec![text(t!("ui-replay-sections-loadout_none").into_owned())]
        } else {
            let modules = build.loadout.iter().filter_map(|module| {
                let name = module.name.clone()?;
                Some(text_row(name, module.description.clone()))
            });
            std::iter::once(heading(t!("ui-replay-sections-loadout").into_owned())).chain(modules).collect()
        };
        let no_skills = || text(t!("ui-replay-sections-captain_skills_none").into_owned());
        let skills = match build.captain_skills.as_ref() {
            Some(skills) => vec![
                heading(t!("ui-replay-sections-captain_skills").into_owned()),
                if skills.is_empty() { no_skills() } else { captain_skill_grid_view(skills, art) },
            ],
            None => vec![no_skills()],
        };

        Self { upgrades, signals, loadout, skills }
    }
}

/// `sections` from top to bottom with a rule between each two, leaving out the empty ones.
pub fn ruled(sections: impl IntoIterator<Item = Vec<AnyView>>) -> Vec<AnyView> {
    let mut parts = Vec::new();
    for section in sections.into_iter().filter(|section| !section.is_empty()) {
        if !parts.is_empty() {
            parts.push(separator());
        }
        parts.extend(section);
    }

    parts
}

pub fn text(text: impl Into<String>) -> AnyView {
    let text = text.into();
    AnyView::new(view! { text {{text}} })
}

pub fn heading(text: String) -> AnyView {
    AnyView::new(view! { text(class = "wt-build-heading") {{text}} })
}

pub fn separator() -> AnyView {
    AnyView::new(view! { Separator() })
}

/// A module or signal: its icon once read, else its name.
fn module_cell(module: &TranslatedModule, testid: &'static str, icon: Icon, art: GameArt) -> AnyView {
    let name = module.name.clone().unwrap_or_else(|| module.game_params_name.clone());
    let shown = icon.clone();
    let label = name.clone();
    let cell = AnyView::new(view! {
        box(class = "wt-build-cell", attr:data-testid = testid, attr:data-name = name.clone()) {
            {move || shown.view(art, false).unwrap_or_else(|| text(label.clone()))}
        }
    });
    with_tip(cell, icon_tip(name, module.description.as_deref(), Some((art, icon))))
}

fn modernization_slots_view(slots: &[Option<TranslatedModule>], art: GameArt) -> AnyView {
    let cells: Vec<AnyView> = slots
        .iter()
        .map(|slot| match slot {
            Some(module) => {
                let key = ArtKey::Modernization(module.game_params_name.clone());
                module_cell(module, "replay-modernization", Icon::new(key, MODULE_ICON_SIZE, Backdrop::DarkTile), art)
            }
            None => AnyView::new(view! { box(class = "wt-build-empty-slot") {"-"} }),
        })
        .collect();
    AnyView::new(view! { row(class = "wt-build-cells") {{cells}} })
}

fn signals_view(signals: &[TranslatedModule], art: GameArt) -> AnyView {
    let cells: Vec<AnyView> = signals
        .iter()
        .map(|signal| {
            let key = ArtKey::SignalFlag(signal.game_params_name.clone());
            module_cell(signal, "replay-signal", Icon::new(key, MODULE_ICON_SIZE, Backdrop::Bare), art)
        })
        .collect();
    AnyView::new(view! { row(class = "wt-build-cells") {{cells}} })
}

/// Plain text, with `tip` on hover when there is one.
pub fn text_row(label: String, tip: Option<String>) -> AnyView {
    match tip.filter(|tip| !tip.is_empty()) {
        Some(tip) => with_tip(text(label), move || text(tip.clone())),
        None => text(label),
    }
}

/// One line per skill-point tier: the point cost, then each skill in that tier, dimmed when not
/// learned.
fn captain_skill_grid_view(tiers: &[SkillGridRow], art: GameArt) -> AnyView {
    let lines: Vec<AnyView> = tiers
        .iter()
        .map(|tier| {
            let cost = tier.point_cost.map(|c| c.get().to_string()).unwrap_or_default();
            let cells: Vec<AnyView> = tier.skills.iter().map(|skill| skill_cell(skill, art)).collect();
            AnyView::new(view! {
                row(class = "wt-build-skills__tier") {
                    text(class = "wt-build-skills__cost") {{cost}}
                    {cells}
                }
            })
        })
        .collect();
    AnyView::new(view! { column(class = "wt-build-skills") {{lines}} })
}

/// A skill's icon on its tile, the glyph dimmed when not learned so the grid keeps its shape; its
/// cost and name until the icon is read.
fn skill_cell(skill: &SkillGridSkill, art: GameArt) -> AnyView {
    let name = skill.name.clone().unwrap_or_else(|| skill.internal_name.as_str().to_string());
    let cost = skill.point_cost.map(|c| format!(" ({} pt)", c.get())).unwrap_or_default();
    let label = match skill.point_cost {
        Some(c) => format!("({}) {name}", c.get()),
        None => name.clone(),
    };
    let class = if skill.learned { "wt-build-cell" } else { "wt-build-cell wt-build-skill--unlearned" };
    let learned = skill.learned.then(String::new);
    let dimmed = !skill.learned;
    let icon = Icon::new(ArtKey::CrewSkill(skill.internal_name.clone()), MODULE_ICON_SIZE, Backdrop::DarkTile);
    let shown = icon.clone();
    let cell = AnyView::new(view! {
        box(class = class, attr:data-testid = "replay-skill", attr:data-learned = learned, attr:data-name = name.clone()) {
            {move || shown.view(art, dimmed).unwrap_or_else(|| text(label.clone()))}
        }
    });
    with_tip(cell, icon_tip(format!("{name}{cost}"), skill.description.as_deref(), Some((art, icon))))
}
