//! One open replay: its header (the outcome, the match, the recording player's figures counted up
//! once, the team damage), the player table its owner supplies, and a side panel that slides in
//! with the chat, the battle's timeline or, in debug mode, the raw JSON payloads.
//!
//! The panel reads its replay through the replay loader, which reports its work on the status
//! bar, and again whenever its [`PanelControl`] asks or another recording of the battle is added.
//!
//! # The table slot
//!
//! The panel does not draw the player table. Its owner passes a [`TableSlot`], built once per
//! loaded battle with a [`PanelTable`]: the model (a signal, replaced when the recording player's
//! figures are hidden, a rating table arrives or player names are anonymized), the debug flag, the
//! [`PlayerDetail`] that draws a row's expanded content, and the callback that shows a row's raw
//! metadata in the side panel.
//! [`player_table_slot`](crate::tabs::replays::player_table_slot) is the slot that draws the
//! replay's [`PlayerTable`](crate::tabs::replays::table::PlayerTable).

pub mod chat;
pub mod expanded;
mod figures;
mod raw_json;
#[cfg(test)]
pub(crate) mod tests;
pub mod timeline;

use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use jiff::Timestamp;
use landaire_ui::FadeInProps;
use landaire_ui::LoadingLineProps;
use landaire_ui::TableSkeletonProps;
use landaire_ui::TippedProps;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_core::pseudonym::NameDisplay;
use wows_replays::analyzer::battle_controller::BattleResult;
use wows_toolkit_config::ReplayExportFormat;
use wows_toolkit_config::index::query;
use wows_toolkit_replay_data::columns::ReplayColumn;
use wows_toolkit_replay_data::error::ReplayLoadError;
use wows_toolkit_replay_data::load::LoadedGameData;
use wows_toolkit_replay_data::load::ParsedReplay;
use wows_toolkit_replay_data::load::Perspectives;
use wows_toolkit_replay_data::loader::LoadRequest;
use wows_toolkit_replay_data::loader::ReadPriority;
use wows_toolkit_replay_data::minimap_preview;
use wows_toolkit_replay_data::model::ChatMessage;
use wows_toolkit_replay_data::model::MatchContext;
use wows_toolkit_replay_data::model::PlayerRow;
use wows_toolkit_replay_data::model::ReplayReportModel;
use wows_toolkit_replay_data::model::battle_title;
use wows_toolkit_replay_data::replay_dir::MissingBuild;
use wows_toolkit_viewmodel::formatting::relative_age_text;
use wows_toolkit_viewmodel::listing_row::listed_date_time;
use wows_toolkit_viewmodel::personal_rating::BattleRating;
use wows_toolkit_viewmodel::personal_rating::PersonalRatingData;
use wows_toolkit_viewmodel::replay_export::FlattenedVehicle;
use wows_toolkit_viewmodel::replay_export::Match as ExportedMatch;
use wows_toolkit_viewmodel::stats::PerGameStat;
use wows_toolkit_viewmodel::twitch;
use wowsunpack::game_params::types::Species;
use wt_translations::t;
use zgui::component;
use zgui::css;
use zgui::reactive::ArcRwSignal;
use zgui::reactive::Callable;
use zgui::reactive::LocalStorage;
use zgui::reactive::Memo;
use zgui::reactive::Owner;
use zgui::reactive::RenderEffect;
use zgui::reactive::RwSignal;
use zgui::reactive::Signal;
use zgui::reactive::StoredValue;
use zgui::reactive::UnsyncCallback;
use zgui::reactive::on_cleanup_local;
use zgui::reactive::prelude::Get;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::Set;
use zgui::reactive::prelude::SetValue;
use zgui::reactive::prelude::Update;
use zgui::reactive::prelude::UpdateUntracked;
use zgui::reactive::prelude::UpdateValue;
use zgui::reactive::prelude::With;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::IntoView;
use zgui::view::ShowProps;
use zgui::view::install_stylesheet;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::DropdownMenuContentProps;
use zgui_ui::DropdownMenuProps;
use zgui_ui::DropdownMenuTriggerProps;
use zgui_ui::MenuCheckboxItemProps;
use zgui_ui::MenuItemProps;
use zgui_ui::MenuLabelProps;
use zgui_ui::MenuSeparatorProps;
use zgui_ui_primitives::Binding;

use crate::icons::AppIconProps;
use crate::long_job::long_job;
use crate::long_job::short_job;
use crate::player_name::PlayerNameProps;
use crate::player_name::unbracketed;
use crate::services::Services;
use crate::shell::Shell;
use crate::shell::tabs::ModeHint;
use crate::tabs::replays::browser::controls;
use crate::tabs::replays::browser::files;
use crate::tabs::replays::panel::chat::ChatDisclosureProps;
use crate::tabs::replays::panel::chat::ChatPanelProps;
use crate::tabs::replays::panel::expanded::ColumnDetailProps;
use crate::tabs::replays::panel::expanded::SHARE_MODE;
use crate::tabs::replays::panel::expanded::ShareRows;
use crate::tabs::replays::panel::expanded::has_column_detail;
use crate::tabs::replays::panel::figures::DamageSplitProps;
use crate::tabs::replays::panel::figures::OwnFigures;
use crate::tabs::replays::panel::figures::StatTilesProps;
use crate::tabs::replays::panel::raw_json::RawJsonPanelProps;
use crate::tabs::replays::panel::timeline::ReadEvents;
use crate::tabs::replays::panel::timeline::TimelinePanelProps;
use crate::tabs::replays::panel::timeline::TimelineSource;
use crate::tabs::replays::panel::timeline::TimelineState;
use crate::tabs::replays::table::PlayerDetail;
use crate::tabs::replays::table::PlayerDetailCx;

const SHEET: &str = "wt-replay-panel";

const CSS: &str = css!(
    ".wt-rp {
        position: relative;
        display: flex;
        flex-direction: column;
        flex: 1 1 auto;
        min-width: 0;
        min-height: 0;
    }
    .wt-rp-loaded { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
    .wt-rp-failed {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 8px;
        font-size: 14px;
    }
    .wt-rp-failed__title { font-weight: 700; }
    .wt-rp-dim { color: var(--wt-color-text-dim); }
    .wt-rp-win { color: var(--wt-color-win); }
    .wt-rp-loss { color: var(--wt-color-loss); }
    .wt-rp-band { display: flex; flex-direction: column; flex: none; }
    .wt-rp-band[data-result=\"win\"] {
        background: linear-gradient(90deg, color-mix(in srgb, var(--wt-color-win) 12%, transparent), transparent);
    }
    .wt-rp-band[data-result=\"loss\"] {
        background: linear-gradient(90deg, color-mix(in srgb, var(--wt-color-loss) 12%, transparent), transparent);
    }
    .wt-rp-band[data-result=\"draw\"] {
        background: linear-gradient(90deg, color-mix(in srgb, var(--wt-color-draw) 12%, transparent), transparent);
    }
    .wt-rp-header {
        display: flex;
        flex-direction: row;
        align-items: center;
        justify-content: space-between;
        gap: 4px;
        padding-right: 8px;
    }
    .wt-rp-header__start, .wt-rp-header__end {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        gap: 4px;
    }
    .wt-rp-outcome {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        gap: 4px;
        padding: 4px 8px;
        font-weight: 700;
    }
    .wt-rp-outcome[data-result=\"win\"] { color: var(--wt-color-win); }
    .wt-rp-outcome[data-result=\"loss\"] { color: var(--wt-color-loss); }
    .wt-rp-outcome[data-result=\"draw\"] { color: var(--wt-color-draw); }
    .wt-rp-incomplete {
        display: flex;
        flex-direction: row;
        align-items: center;
        gap: 4px;
        padding-left: 8px;
        font-size: 14px;
        font-weight: 700;
        color: var(--wt-color-warn);
    }
    .wt-rp-chat-toggle[data-selected] { background-color: var(--lui-color-selection); }
    .zui-menu__label.wt-rp-menu-heading { color: var(--wt-color-text-dim); font-weight: 400; }
    .wt-rp-context {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        flex: none;
        align-items: center;
        gap: 4px;
        padding: 0 8px 4px 8px;
        font-size: 12px;
        color: var(--wt-color-text-dim);
    }
    .wt-rp-context__item { display: flex; flex-direction: row; flex: none; align-items: center; gap: 4px; }
    .wt-rp-figures {
        display: flex;
        flex-direction: row;
        flex-wrap: wrap;
        flex: none;
        align-items: center;
        gap: 8px;
        padding: 0 8px 4px 8px;
    }
    .wt-rp-tile {
        display: flex;
        flex-direction: column;
        flex: none;
        min-width: 64px;
        padding: 2px 8px;
        border: 1px solid var(--lui-color-border);
        border-radius: 6px;
        background-color: var(--lui-color-card);
    }
    .wt-rp-tile-trigger { display: flex; flex: none; }
    .wt-rp-tile__label { font-size: 12px; color: var(--wt-color-text-dim); }
    .wt-rp-tile__value { font-size: 14px; font-weight: 700; font-variant-numeric: tabular-nums; }
    .wt-rp-economics { display: flex; flex-direction: column; gap: 6px; font-size: 0.75rem; }
    .wt-rp-economics__group { display: flex; flex-direction: column; gap: 1px; }
    .wt-rp-economics__line {
        display: flex;
        flex-direction: row;
        justify-content: space-between;
        gap: 16px;
        font-variant-numeric: tabular-nums;
    }
    .wt-rp-economics__line[data-total] { font-weight: 700; }
    .wt-rp-economics__label { color: var(--wt-color-text-dim); }
    .wt-rp-economics__line[data-total] > .wt-rp-economics__label { color: var(--lui-color-text); }
    .wt-rp-split {
        display: flex;
        flex-direction: row;
        align-items: center;
        min-width: 0;
        gap: 4px;
        font-size: 12px;
        font-variant-numeric: tabular-nums;
    }
    .wt-rp-split__bar {
        display: flex;
        flex-direction: row;
        min-width: 40px;
        width: 160px;
        height: 6px;
        overflow: hidden;
        border: 1px solid var(--lui-color-border);
        border-radius: 2px;
    }
    .wt-rp-split__allies { height: 100%; background-color: var(--wt-color-win); }
    .wt-rp-split__enemies { height: 100%; background-color: var(--wt-color-loss); }
    .wt-rp-body { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
    .wt-rp-table { display: flex; flex-direction: column; flex: 1 1 auto; min-width: 0; min-height: 0; }
    .wt-rp-side { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
    .wt-rp-side__head {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        padding: 4px 8px;
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-rp-side__title {
        flex: 1 1 auto;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        font-size: 14px;
        font-weight: 700;
    }
    .wt-rp-chat-bar {
        display: flex;
        flex-direction: row;
        flex: none;
        justify-content: flex-end;
        padding: 4px 8px;
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-rp-chat-disclosure { gap: 6px; min-width: 0; }
    .wt-rp-chat { display: flex; flex-direction: column; flex: 1 1 auto; min-height: 0; }
    .wt-rp-chat__toolbar {
        display: flex;
        flex-direction: row;
        flex: none;
        align-items: center;
        gap: 4px;
        padding: 4px 8px;
        border-bottom: 1px solid var(--lui-color-border);
    }
    .wt-rp-chat__log { flex: 1 1 auto; min-height: 0; }
    .wt-rp-chat__row {
        position: relative;
        display: flex;
        flex-direction: row;
        padding: 6px 8px;
        border-bottom: 1px solid var(--lui-color-border);
        font-size: 14px;
    }
    .wt-rp-chat__text { display: flex; flex-direction: column; gap: 2px; padding-right: 24px; min-width: 0; }
    .wt-rp-chat__who { display: flex; flex-direction: row; gap: 4px; }
    .wt-rp-chat__sender { display: flex; flex-direction: row; align-items: center; min-width: 0; }
    .wt-rp-chat__clan { color: var(--wt-clan-light); }
    @media (prefers-color-scheme: dark) {
        .wt-rp-chat__clan { color: var(--wt-clan-dark); }
    }
    .wt-rp-chat__body { white-space: pre-wrap; }
    .wt-rp-chat__copy { position: absolute; top: 4px; right: 4px; visibility: hidden; }
    .wt-rp-chat__row:hover > .wt-rp-chat__copy { visibility: visible; }"
);

/// How wide the side panel opens, and how far it may be dragged.
const SIDE_PANEL_WIDTH: landaire_ui::PanelWidth = landaire_ui::PanelWidth(360.0);
const SIDE_PANEL_RANGE: landaire_ui::WidthRange =
    landaire_ui::WidthRange { min: landaire_ui::PanelWidth(240.0), max: landaire_ui::PanelWidth(720.0) };

/// How many other recordings one tab reads alongside its own. Each is a decompressed packet
/// stream held while the tab is open; a full enemy team is eleven.
const MAX_ALTS: usize = 11;

/// What the side panel shows. Chat, the timeline and the debug viewers share it, since only one
/// is useful at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidePanel {
    None,
    Chat,
    RawMetadata,
    RawResults,
    /// The results with their positional arrays resolved to named fields.
    MappedResults,
    /// One row's metadata, opened from that row's menu.
    RawPlayerMetadata,
    /// The battle's events, opened from the Actions menu.
    Timeline,
}

impl SidePanel {
    const fn title_key(self) -> Option<&'static str> {
        match self {
            SidePanel::None => None,
            SidePanel::Chat => Some("ui-replay-game_chat"),
            SidePanel::RawMetadata => Some("ui-replay-debug-raw_metadata"),
            SidePanel::RawResults => Some("ui-replay-debug-raw_results"),
            SidePanel::MappedResults => Some("ui-replay-debug-mapped_results"),
            SidePanel::RawPlayerMetadata => Some("ui-replay-debug-player_metadata"),
            SidePanel::Timeline => Some("ui-replay-timeline"),
        }
    }

    const fn debug_only(self) -> bool {
        matches!(self, SidePanel::RawMetadata | SidePanel::RawResults | SidePanel::MappedResults)
    }
}

/// Why a tab reads its replay again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReparseCause {
    /// The file on disk changed, which is how the results of a battle the client left early
    /// arrive.
    FileRewritten,
    /// A mapping or game data the battle is read through has arrived.
    GameDataArrived,
    /// A recording of the same battle was added or taken back out.
    AltPerspective,
    /// The game's names were rewritten in another language.
    LanguageChanged,
}

impl ReparseCause {
    /// The cause of one read that answers both requests. A file change outranks the others,
    /// since only it is announced.
    fn with(self, other: Self) -> Self {
        if other == Self::FileRewritten { other } else { self }
    }
}

/// How a tab came to be open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabOpening {
    /// The reader opened it, and waits on its first read.
    Asked,
    /// A saved layout reopened it.
    Restored,
}

/// Where a read waits behind the others the loader holds: a read the reader waits on goes ahead
/// of re-reads and restored tabs.
fn read_priority(opening: TabOpening, cause: Option<ReparseCause>) -> ReadPriority {
    match (cause, opening) {
        (None, TabOpening::Asked) | (Some(ReparseCause::AltPerspective), _) => ReadPriority::Asked,
        (None, TabOpening::Restored)
        | (Some(ReparseCause::FileRewritten | ReparseCause::GameDataArrived | ReparseCause::LanguageChanged), _) => {
            ReadPriority::Background
        }
    }
}

/// What the panel's owner drives it through, and what the panel read. `Copy`; make one per panel
/// in a scope that outlives the panel's view, so a view the dock builds again shows the battle
/// without reading the file again.
#[derive(Clone, Copy)]
pub struct PanelControl {
    opening: TabOpening,
    reparse: RwSignal<Option<(u64, ReparseCause)>, LocalStorage>,
    state: RwSignal<LoadState, LocalStorage>,
    /// The other recordings the battle is read through.
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
    /// The recording just added, on trial in the next read and only that one.
    alt_on_trial: StoredValue<Option<PathBuf>>,
    /// Whether the header's figures have counted up.
    counted: StoredValue<bool>,
    /// Why a read cut short with its view was asked for, owed by the next view.
    owed: StoredValue<Option<ReparseCause>>,
    /// The open rows that list damage shares, which Alt flips.
    share_rows: ShareRows,
    /// The timeline's events and filter, kept for when it is opened again.
    timeline: TimelineState,
}

impl PanelControl {
    pub fn new(opening: TabOpening) -> Self {
        Self {
            opening,
            reparse: RwSignal::new_local(None),
            state: RwSignal::new_local(LoadState::Loading),
            alts: RwSignal::new_local(Vec::new()),
            alt_on_trial: StoredValue::new(None),
            counted: StoredValue::new(false),
            owed: StoredValue::new(None),
            share_rows: ShareRows::new(),
            timeline: TimelineState::new(),
        }
    }

    /// Reads the replay again.
    pub fn reparse(self, cause: ReparseCause) {
        self.reparse.update(|asked| {
            let next = asked.map_or(1, |(count, _)| count + 1);
            *asked = Some((next, cause));
        });
    }

    /// Lets go of the battle read, as the panel closes for good.
    pub fn release(self) {
        // Untracked: a view still up is going away this turn, and is not built again for it.
        self.state.try_update_untracked(|state| *state = LoadState::Loading);
        self.alts.try_update_untracked(Vec::clear);
        self.timeline.release();
    }

    /// Hands a read the view could not finish to the next view, with the recording it had on
    /// trial. Called as a view is disposed of, when the control may be going too.
    fn owe(self, cause: Option<ReparseCause>, trial: Option<PathBuf>) {
        if trial.is_some() {
            self.alt_on_trial.try_set_value(trial);
        }
        if let Some(cause) = cause {
            self.owed.try_update_value(|owed| *owed = Some(owed.map_or(cause, |owed| owed.with(cause))));
        }
    }

    /// Why the battle failed to read, when it did.
    #[cfg(test)]
    pub fn failure(self) -> Option<String> {
        self.state.with_untracked(|state| match state {
            LoadState::Failed(reason) => Some(reason.clone()),
            LoadState::Loading | LoadState::Loaded(_) => None,
        })
    }

    /// Whether the battle as read may lack its results: the read failed, found none in the file,
    /// or is still under way and may have started before the game finished writing it.
    pub fn may_lack_results(self) -> bool {
        self.state.with_untracked(|state| match state {
            LoadState::Failed(_) | LoadState::Loading => true,
            LoadState::Loaded(loaded) => loaded.raw_results.is_none(),
        })
    }

    /// What the panel's tab says about its battle. Reactive.
    pub fn title(self) -> PanelTitle {
        self.state.with(|state| match state {
            LoadState::Loading => PanelTitle::Reading,
            LoadState::Loaded(loaded) => PanelTitle::Read { title: loaded.title.clone(), ship: loaded.ship.clone() },
            LoadState::Failed(_) => PanelTitle::Failed,
        })
    }

    /// The recording player's game as the latest read found it. Untracked.
    pub fn read_game(self) -> ReadGame {
        self.state.with_untracked(|state| match state {
            LoadState::Loading => ReadGame::Reading,
            LoadState::Loaded(loaded) => ReadGame::Landed(loaded.session_game.clone().map(Box::new)),
            LoadState::Failed(_) => ReadGame::Landed(None),
        })
    }

    /// The build the battle on screen was read through. Reactive.
    pub fn battle_build(self) -> Option<Arc<LoadedGameData>> {
        self.state.with(|state| match state {
            LoadState::Loaded(loaded) => loaded.battle_build.clone(),
            LoadState::Loading | LoadState::Failed(_) => None,
        })
    }

    /// The other recordings merged into this tab's battle. Untracked.
    pub fn alts(self) -> Vec<PathBuf> {
        self.alts.get_untracked()
    }

    /// The held-key mode the panel's open rows offer. Reactive.
    pub fn mode(self) -> Option<ModeHint> {
        self.share_rows.any().then_some(SHARE_MODE)
    }

    /// Marks the open row `id` as listing damage shares, as its detail does once drawn.
    #[cfg(test)]
    pub fn note_shares_for_test(self, id: crate::tabs::replays::table::RowId) {
        self.share_rows.mark(id, wows_toolkit_replay_data::columns::ReplayColumn::ActualDamage, true);
    }

    /// Why the replay was last asked to be read again.
    #[cfg(test)]
    pub fn asked_reparse_for_test(self) -> Option<ReparseCause> {
        self.reparse.with_untracked(|asked| asked.map(|(_, cause)| cause))
    }
}

/// A panel asked for its battle to be played back, with the other recordings it reads it through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderRequest {
    pub path: PathBuf,
    pub alts: Vec<PathBuf>,
}

/// A panel read a battle whose result mapping does not belong to its build; the owner can fetch
/// one and then [`PanelControl::reparse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstantsMismatched {
    pub build: u32,
    pub version: Option<String>,
}

/// What a panel's tab says about its battle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelTitle {
    Reading,
    /// "{ship} - {map}", with the recording player's ship when the battle names it.
    Read {
        title: String,
        ship: Option<TitleShip>,
    },
    Failed,
}

/// What a panel's reads found of the recording player's game.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadGame {
    /// No read has landed yet.
    Reading,
    /// The latest read's game; `None` when the read failed or found no game to count.
    Landed(Option<Box<PerGameStat>>),
}

/// The recording player's ship, as its tab marks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleShip {
    /// The nation's name in the game params.
    pub nation: Option<String>,
    pub class: Species,
}

/// What the table slot is built with.
#[derive(Clone)]
pub struct PanelTable {
    pub model: Signal<Rc<ReplayReportModel>, LocalStorage>,
    pub debug: Signal<bool, LocalStorage>,
    pub detail: PlayerDetail,
    /// Shows a row's raw metadata JSON in the side panel.
    pub on_view_raw_json: UnsyncCallback<String>,
    /// Whose recordings the battle was read from.
    pub perspectives: Perspectives,
    /// The build the battle was read through.
    pub battle_build: Option<Arc<LoadedGameData>>,
}

/// Builds the player table for a loaded battle.
pub type TableSlot = Rc<dyn Fn(PanelTable) -> AnyView>;

/// What the panel tells its owner.
#[derive(Clone, Default)]
pub struct PanelEvents {
    /// The header's Render button. The button is left out without it.
    pub on_render: Option<UnsyncCallback<RenderRequest>>,
    pub on_constants_mismatched: Option<UnsyncCallback<ConstantsMismatched>>,
    /// A read landed, which [`PanelControl::read_game`] then answers with.
    pub on_read: Option<UnsyncCallback<()>>,
    /// The battle's build is not on this machine; the owner can offer to fetch it and then
    /// [`PanelControl::reparse`].
    pub on_build_missing: Option<UnsyncCallback<MissingBuild>>,
}

/// A read battle and what its panels show. Owned by no scope, so it outlives the view that read it.
struct Loaded {
    title: String,
    /// The recording player's ship, for the tab.
    ship: Option<TitleShip>,
    battle_result: Option<BattleResult>,
    model: ArcRwSignal<Rc<ReplayReportModel>>,
    chat: Option<Rc<[ChatMessage]>>,
    /// Shared rather than copied into an `Rc<str>`: a payload can be megabytes.
    raw_metadata: Rc<String>,
    raw_results: Option<Rc<String>>,
    mapped_results: Option<Rc<String>>,
    own_figures: Option<OwnFigures>,
    export: ExportedMatch,
    export_stem: String,
    /// The recording player's game, as the session stats count it.
    session_game: Option<PerGameStat>,
    /// Whose recordings the battle was read from.
    perspectives: Perspectives,
    /// The build the battle was read through. `None` for a battle a test hands the panel.
    battle_build: Option<Arc<LoadedGameData>>,
}

#[derive(Clone)]
enum LoadState {
    Loading,
    Loaded(Rc<Loaded>),
    Failed(String),
}

impl LoadState {
    fn loaded(&self) -> Option<Rc<Loaded>> {
        match self {
            LoadState::Loaded(loaded) => Some(Rc::clone(loaded)),
            _ => None,
        }
    }
}

/// A read under way, as the next view asks for it again when this one goes before it lands.
#[derive(Clone)]
struct Underway {
    cause: Option<ReparseCause>,
    trial: Option<PathBuf>,
}

/// Which branch of [`LoadState`] is up, so a re-read that lands does not rebuild the view twice.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StateKind {
    Loading,
    Loaded,
    Failed,
}

/// The model with `edit` applied. The model is shared with the table, so a change is a new one.
fn edited_model(model: &ReplayReportModel, edit: impl FnOnce(&mut ReplayReportModel)) -> Rc<ReplayReportModel> {
    let mut copy = ReplayReportModel {
        self_team: model.self_team,
        rows: model.rows.clone(),
        battle_result: model.battle_result,
        match_contribution_withheld: model.match_contribution_withheld,
        columns: model.columns.clone(),
        map: model.map.clone(),
        chat: model.chat.clone(),
        timestamp: model.timestamp,
        context: model.context.clone(),
        economics: model.economics,
    };
    edit(&mut copy);
    Rc::new(copy)
}

/// What a panel opens: the replay, the columns it starts with, and the rating table if one is
/// loaded.
#[derive(Clone)]
pub struct PanelSetup {
    pub path: PathBuf,
    pub columns: Vec<ReplayColumn>,
    pub personal_rating: Option<Arc<PersonalRatingData>>,
}

/// One open replay.
#[component]
pub fn ReplayPanel(
    setup: PanelSetup,
    table: TableSlot,
    #[prop(optional)] control: Option<PanelControl>,
    #[prop(optional)] events: PanelEvents,
    /// The visible columns, when the owner changes them after the panel opens.
    #[prop(into, optional)]
    columns: Option<Signal<Vec<ReplayColumn>, LocalStorage>>,
    /// The rating table, when it arrives after the panel opens.
    #[prop(into, optional)]
    personal_rating: Option<Signal<Option<Arc<PersonalRatingData>>, LocalStorage>>,
) -> impl IntoView {
    install_stylesheet(SHEET, CSS);
    let services = Services::current();
    let shell = Shell::current();
    let control = control.unwrap_or_else(|| PanelControl::new(TabOpening::Asked));
    let PanelSetup { path, columns: initial_columns, personal_rating: initial_rating } = setup;

    let state = control.state;
    // A test hands the panel a battle rather than a replay to parse.
    #[cfg(test)]
    if let Some(loaded) = tests::SEED.with(|seed| seed.borrow_mut().take()) {
        state.set(LoadState::Loaded(Rc::new(loaded)));
    }
    let side = RwSignal::new_local(SidePanel::None);
    // What the slot shows, kept while it slides shut.
    let shown_side = RwSignal::new_local(SidePanel::None);
    let player_metadata: RwSignal<Option<Rc<String>>, LocalStorage> = RwSignal::new_local(None);
    let side_width = RwSignal::new_local(SIDE_PANEL_WIDTH);
    let alts = control.alts;
    let parsing = RwSignal::new_local(false);
    // A read asked for while another runs, folded into one follow-up read.
    let queued: StoredValue<Option<ReparseCause>> = StoredValue::new(None);
    // The read under way, handed to the next view if this one goes first.
    let underway: StoredValue<Option<Underway>> = StoredValue::new(None);
    // Work started from a menu or an effect runs under the panel, so it outlives them.
    let owner = StoredValue::new_local(Owner::current());
    let debug = Signal::derive_local(move || shell.debug_mode.get());
    let settings = services.settings;
    let names = Memo::new(move |_| settings.name_display());
    let chat_collapsed =
        Signal::derive_local(move || settings.read(|settings| settings.replay.chat_collapsed).unwrap_or(false));
    let path = StoredValue::new(path);
    let columns_now = StoredValue::new(initial_columns);
    let rating_now = StoredValue::new(initial_rating);
    let events = StoredValue::new_local(events);

    // A read cut short with this view, and any asked for behind it, fall to the next view.
    on_cleanup_local(move || {
        let Some(cut) = underway.try_get_value().flatten() else { return };
        control.owe(cut.cause, cut.trial);
        control.owe(queued.try_get_value().flatten(), None);
    });

    // A debug viewer whose gate closes goes with it, so it is not left open with no way back.
    follow(move |_| {
        if !debug.get() && side.get_untracked().debug_only() {
            side.set(SidePanel::None);
        }
    });
    follow(move |_| {
        let now = side.get();
        if now != SidePanel::None {
            shown_side.set(now);
        }
    });

    if let Some(columns) = columns {
        follow(move |_| {
            let columns = columns.get();
            columns_now.set_value(columns.clone());
            if let Some(loaded) = state.with_untracked(LoadState::loaded) {
                loaded.model.update(|model| *model = edited_model(model, |model| model.columns = columns));
            }
        });
    }
    if let Some(personal_rating) = personal_rating {
        follow(move |_| {
            let Some(table) = personal_rating.get() else { return };
            rating_now.set_value(Some(Arc::clone(&table)));
            if let Some(loaded) = state.with_untracked(LoadState::loaded) {
                loaded
                    .model
                    .update(|model| *model = edited_model(model, |model| model.populate_personal_ratings(&table)));
            }
        });
    }
    follow(move |_| {
        let Some(loaded) = state.with(LoadState::loaded) else { return };
        load_twitch_candidates(services, owner.get_value(), loaded.model.clone());
        load_twitch_history(services, owner.get_value(), loaded.model.clone());
    });

    let read = move |cause: Option<ReparseCause>| {
        if parsing.get_untracked() {
            if let Some(cause) = cause {
                queued.update_value(|queued| *queued = Some(queued.map_or(cause, |queued| queued.with(cause))));
            }
            return;
        }
        let Some(cache) = services.game_data.cache_untracked() else { return };
        let primary = path.get_value();
        let alts_now = alts.get_untracked();
        let rating = rating_now.get_value();
        // The recording just added is on trial in this read, and only this one.
        let trial = control.alt_on_trial.get_value();
        control.alt_on_trial.set_value(None);
        underway.set_value(Some(Underway { cause, trial: trial.clone() }));
        parsing.set(true);
        let reading = services.supervision.replay_loader().map(|loader| {
            loader.read(
                LoadRequest { path: primary.clone(), alts: alts_now, game_data: cache, personal_rating: rating },
                read_priority(control.opening, cause),
            )
        });
        spawn_in(owner.get_value(), async move {
            let result = match reading {
                Some(reading) => reading.await,
                None => Err(ReplayLoadError::LoaderGone { path: primary }),
            };
            underway.set_value(None);
            parsing.set(false);
            let cx = ApplyCx { state, alts, trial, columns_now, rating_now, events, shell, cause };
            if let Some(next) = land_read(cx, queued, result) {
                control.reparse(next);
            }
        });
    };

    // The first read waits for the game data; later ones come from the control. A view the dock
    // builds again shows what was read, unless the view before it was cut off mid-read.
    let first_read = StoredValue::new(false);
    follow(move |_| {
        if services.game_data.cache().is_some() && !first_read.get_value() {
            first_read.set_value(true);
            let owed = control.owed.get_value();
            control.owed.set_value(None);
            let unread = state.with_untracked(|state| matches!(state, LoadState::Loading));
            if unread || owed.is_some() {
                read(owed);
            }
        }
    });
    follow(move |previous: Option<()>| {
        let asked = control.reparse.get();
        if previous.is_some()
            && let Some((_, cause)) = asked
        {
            read(Some(cause));
        }
    });

    let add_alt = move || {
        if alts.with_untracked(Vec::len) >= MAX_ALTS {
            shell.toasts().warn(t!("ui-replay-load_alt_perspective_limit", limit = MAX_ALTS).into_owned());
            return;
        }
        let Some(cache) = services.game_data.cache_untracked() else { return };
        let asked = wows_toolkit_services::dialog::pick_file(
            Some(&t!("ui-replay-load_alt_perspective")),
            Some(wows_toolkit_services::dialog::REPLAYS),
        );
        let primary = path.get_value();
        spawn_in(owner.get_value(), async move {
            let alt = match asked.await {
                Ok(Some(alt)) => alt,
                Ok(None) => return,
                Err(err) => {
                    shell.toasts().failed(t!("ui-dialogs-file_dialog_failed", reason = err).into_owned());
                    return;
                }
            };
            let checked = alt.clone();
            let check = long_job(move || wows_toolkit_replay_data::load::check_alt(&primary, &checked, &cache))
                .await
                .unwrap_or_else(|panicked| Err(ReplayLoadError::Panicked { report: panicked.report }));
            match check {
                Ok(()) => {
                    if alts.with_untracked(|kept| kept.iter().any(|kept| same_file(kept, &alt))) {
                        return;
                    }
                    control.alt_on_trial.set_value(Some(alt.clone()));
                    alts.update(|kept| kept.push(alt));
                    control.reparse(ReparseCause::AltPerspective);
                }
                Err(refused) => {
                    shell
                        .toasts()
                        .failed(t!("ui-replay-load_alt_perspective_failed", error = refused.to_string()).into_owned());
                }
            }
        });
    };

    let add_alt: Rc<dyn Fn()> = Rc::new(add_alt);
    let on_view_raw_json = UnsyncCallback::new(move |json: String| {
        player_metadata.set(Some(Rc::new(json)));
        side.set(SidePanel::RawPlayerMetadata);
    });
    let table = StoredValue::new_local(table);
    let kind = zgui::reactive::Memo::new(move |_| match state.get() {
        LoadState::Loading => StateKind::Loading,
        LoadState::Loaded(_) => StateKind::Loaded,
        LoadState::Failed(_) => StateKind::Failed,
    });

    let body = move || match kind.get() {
        StateKind::Loading => AnyView::new(view! {
            TableSkeleton(label = t!("ui-replay-loading").into_owned(), attr:data-testid = "replay-panel-loading")
        }),
        StateKind::Failed => {
            let reason = move || {
                state.with(|state| match state {
                    LoadState::Failed(reason) => reason.clone(),
                    _ => String::new(),
                })
            };
            AnyView::new(view! {
                column(class = "wt-rp-failed", attr:data-testid = "replay-panel-failed") {
                    text(class = "wt-rp-failed__title") {{t!("ui-messages-replay_load_failed").into_owned()}}
                    text(class = "wt-rp-dim") {{reason}}
                }
            })
        }
        StateKind::Loaded => {
            // The loaded view is built per battle read, from the latest one.
            let loaded = Signal::derive_local(move || state.get().loaded());
            let run = !control.counted.get_value();
            control.counted.set_value(true);
            let header = HeaderCx {
                loaded,
                side,
                debug,
                parsing,
                alts,
                path,
                events,
                add_alt: Rc::clone(&add_alt),
                export: ExportCx { owner: owner.get_value(), shell },
            };
            let table_view = move || {
                let loaded = loaded.get()?;
                let read = ArcRwSignal::clone(&loaded.model);
                // Pseudonyms go on a copy, so the loaded model and its exports keep the real names.
                let shown = RwSignal::new_local(read.get_untracked());
                follow(move |_| {
                    let model = read.get();
                    let model = match names.get() {
                        NameDisplay::Real => model,
                        NameDisplay::Pseudonym => edited_model(&model, ReplayReportModel::anonymize),
                    };
                    shown.set(model);
                });
                let model: Signal<Rc<ReplayReportModel>, LocalStorage> = Signal::derive_local(move || shown.get());
                let alt_held = Signal::derive_local(move || shell.held_modifiers().alt());
                let perspectives = loaded.perspectives;
                let detail: PlayerDetail = Rc::new(move |cx: PlayerDetailCx| {
                    let PlayerDetailCx { id, row, rows, column, art } = cx;
                    if !has_column_detail(column, &row, &rows, debug.get(), perspectives) {
                        return None;
                    }
                    Some(AnyView::new(view! {
                        ColumnDetail(
                            column = column,
                            id = id,
                            row = row,
                            rows = rows,
                            debug = debug,
                            alt_held = alt_held,
                            art = art,
                            perspectives = perspectives,
                            share_rows = control.share_rows
                        )
                    }))
                });
                let battle_build = loaded.battle_build.clone();
                let table_cx = PanelTable { model, debug, detail, on_view_raw_json, perspectives, battle_build };
                Some(table.with_value(|table| table(table_cx)))
            };
            let timeline = TimelineSlot { state: control.timeline, path, alts };
            let chat_count = Signal::derive_local(move || {
                loaded
                    .with(|loaded| loaded.as_ref().and_then(|loaded| loaded.chat.as_ref()).map_or(0, |chat| chat.len()))
            });
            // A collapsed chat gives its width back to the table and keeps only its caption.
            let chat_folded = move || side.get() == SidePanel::Chat && chat_collapsed.get();
            AnyView::new(view! {
                FadeIn(class = "wt-rp-loaded") {
                    HeaderBand(header = header.clone(), run_count = run)
                    landaire_ui::SideSplit(
                        open = Signal::derive_local(move || side.get() != SidePanel::None && !chat_folded()),
                        width = side_width,
                        range = SIDE_PANEL_RANGE,
                        edge = landaire_ui::SideEdge::Right,
                        resize_label = t!("ui-replay-game_chat").into_owned(),
                        class = "wt-rp-body"
                    ) {
                        landaire_ui::SidePanel(slot) {
                            SideContent(
                                kind = shown_side,
                                side = side,
                                loaded = loaded,
                                player_metadata = player_metadata,
                                timeline = timeline,
                                chat_collapsed = chat_collapsed,
                                chat_count = chat_count
                            )
                        }
                        Show(when = chat_folded) {
                            row(class = "wt-rp-chat-bar", attr:data-testid = "replay-chat-bar") {
                                ChatDisclosure(collapsed = chat_collapsed, count = chat_count)
                            }
                        }
                        box(class = "wt-rp-table", attr:data-testid = "replay-table-slot") {{table_view}}
                    }
                }
            })
        }
    };

    view! {
        column(class = "wt-rp", attr:data-testid = "replay-panel") {{body}}
    }
}

/// Whether two paths name the same recording, through the filesystem's answer where it has one.
fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// What a landed read is folded in with.
struct ApplyCx {
    state: RwSignal<LoadState, LocalStorage>,
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
    /// The recording added for this read, dropped again if the read fails.
    trial: Option<PathBuf>,
    columns_now: StoredValue<Vec<ReplayColumn>>,
    rating_now: StoredValue<Option<Arc<PersonalRatingData>>>,
    events: StoredValue<PanelEvents, LocalStorage>,
    shell: Shell,
    cause: Option<ReparseCause>,
}

/// Folds a landed read into the panel, or drops it when a read was asked for while it ran: the
/// file changed under it, and the read queued behind it shows the newer file. Returns the read to
/// ask for next, if any.
fn land_read(
    cx: ApplyCx,
    queued: StoredValue<Option<ReparseCause>>,
    result: Result<ParsedReplay, ReplayLoadError>,
) -> Option<ReparseCause> {
    // A read with a recording on trial still lands, since only its answer says whether that
    // recording reads.
    let superseded = cx.trial.is_none() && queued.with_value(Option::is_some);
    // A dropped read's cause rides on the queued read.
    let again = if superseded { cx.cause } else { apply_result(cx, result) };
    if let Some(again) = again {
        queued.update_value(|queued| *queued = Some(queued.map_or(again, |queued| queued.with(again))));
    }

    queued.try_update_value(Option::take).flatten()
}

/// Folds a landed read into the panel. Returns the read it asks for next, if any.
fn apply_result(cx: ApplyCx, result: Result<ParsedReplay, ReplayLoadError>) -> Option<ReparseCause> {
    let ApplyCx { state, alts, trial, columns_now, rating_now, events, shell, cause } = cx;
    // A battle the client left early gets its results when the game rewrites the file; that
    // re-read is worth saying.
    let awaited_results = cause == Some(ReparseCause::FileRewritten)
        && state.with_untracked(|state| matches!(state, LoadState::Loaded(loaded) if loaded.raw_results.is_none()));

    match result {
        Ok(parsed) => {
            // The recording on trial merged, so it stays.
            if parsed.indexable.constants_fit == wows_toolkit_viewmodel::index_rows::ConstantsFit::Mismatched
                && let Some(build) = parsed.indexable.version_build
                && let Some(on_mismatch) = events.with_value(|events| events.on_constants_mismatched)
            {
                on_mismatch.run(ConstantsMismatched { build, version: Some(parsed.model.context.version.clone()) });
            }
            let loaded = loaded_state(parsed, columns_now.get_value(), rating_now.get_value());
            if awaited_results && loaded.raw_results.is_some() {
                shell.toasts().info(t!("ui-replay-results_arrived", battle = loaded.title.clone()).into_owned());
            }
            state.set(LoadState::Loaded(Rc::new(loaded)));
            announce_read(events);
            None
        }
        Err(err) => {
            // A read that failed only because of the recording just added drops it and reads the
            // battle again without it: that read also answered whatever was asked alongside the
            // recording, which the battle on screen predates.
            if let Some(refused) = trial {
                alts.update(|kept| kept.retain(|kept| !same_file(kept, &refused)));
                shell
                    .toasts()
                    .failed(t!("ui-replay-load_alt_perspective_failed", error = err.to_string()).into_owned());
                return Some(
                    cause.map_or(ReparseCause::AltPerspective, |cause| ReparseCause::AltPerspective.with(cause)),
                );
            }
            if let ReplayLoadError::UnsupportedVersion { build, version } = &err
                && let Some(on_build_missing) = events.with_value(|events| events.on_build_missing)
            {
                on_build_missing.run(MissingBuild { build: *build, version: version.clone(), replays: 1 });
            }
            shell.toasts().failed(t!("ui-messages-replay_load_failed").into_owned());
            state.set(LoadState::Failed(failure_text(&err)));
            announce_read(events);
            None
        }
    }
}

/// What the panel says of a failed read.
fn failure_text(err: &ReplayLoadError) -> String {
    match err {
        ReplayLoadError::NotEnoughMemory { needed, available } => {
            t!("ui-replay-not_enough_memory", needed = needed.to_string(), available = available.to_string())
                .into_owned()
        }
        _ => err.to_string(),
    }
}

fn announce_read(events: StoredValue<PanelEvents, LocalStorage>) {
    if let Some(on_read) = events.with_value(|events| events.on_read) {
        on_read.run(());
    }
}

/// Builds the loaded state from a parse.
fn loaded_state(parsed: ParsedReplay, columns: Vec<ReplayColumn>, rating: Option<Arc<PersonalRatingData>>) -> Loaded {
    let ParsedReplay {
        mut model,
        export,
        export_stem,
        perspectives,
        raw_metadata_json,
        raw_results_json,
        mapped_results_json,
        fire_chance,
        session_stat,
        indexable,
        game_data,
        ..
    } = parsed;
    // A battle whose results have not arrived is not one the session records. The game writes the file again once they do.
    let session_stat = session_stat.filter(|_| !indexable.results_pending);
    model.columns = columns;
    model.set_fire_chance(fire_chance);
    // The table may have arrived while this replay was parsing.
    if let Some(rating) = rating.as_ref() {
        model.populate_personal_ratings(rating);
    }
    loaded_from_model(
        model,
        export,
        export_stem,
        perspectives,
        Some(game_data),
        DebugPayloads {
            raw_metadata: raw_metadata_json,
            raw_results: raw_results_json,
            mapped_results: mapped_results_json,
        },
        session_stat,
    )
}

/// The debug viewers' payloads.
struct DebugPayloads {
    raw_metadata: String,
    raw_results: Option<String>,
    mapped_results: Option<String>,
}

fn loaded_from_model(
    mut model: ReplayReportModel,
    export: ExportedMatch,
    export_stem: String,
    perspectives: Perspectives,
    battle_build: Option<Arc<LoadedGameData>>,
    payloads: DebugPayloads,
    session_game: Option<PerGameStat>,
) -> Loaded {
    let own = model.rows.iter().find(|row| row.is_self);
    let title = battle_title(own.map(|row| row.ship_name.as_str()).unwrap_or_default(), &model.map);
    let ship = own.map(|row| TitleShip { nation: row.ship_nation.clone(), class: row.ship_class });
    let chat = std::mem::take(&mut model.chat);
    Loaded {
        title,
        ship,
        battle_result: model.battle_result,
        own_figures: OwnFigures::from_model(&model),
        model: ArcRwSignal::new(Rc::new(model)),
        chat: (!chat.is_empty()).then(|| Rc::from(chat)),
        raw_metadata: Rc::new(payloads.raw_metadata),
        raw_results: payloads.raw_results.map(Rc::new),
        mapped_results: payloads.mapped_results.map(Rc::new),
        export,
        export_stem,
        session_game,
        perspectives,
        battle_build,
    }
}

/// What the header band reads.
#[derive(Clone)]
struct HeaderCx {
    loaded: Signal<Option<Rc<Loaded>>, LocalStorage>,
    side: RwSignal<SidePanel, LocalStorage>,
    debug: Signal<bool, LocalStorage>,
    parsing: RwSignal<bool, LocalStorage>,
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
    path: StoredValue<PathBuf>,
    events: StoredValue<PanelEvents, LocalStorage>,
    add_alt: Rc<dyn Fn()>,
    export: ExportCx,
}

/// Where an export runs and reports.
#[derive(Clone)]
struct ExportCx {
    owner: Option<Owner>,
    shell: Shell,
}

fn result_name(result: Option<BattleResult>) -> Option<&'static str> {
    match result? {
        BattleResult::Win(_) => Some("win"),
        BattleResult::Loss(_) => Some("loss"),
        BattleResult::Draw => Some("draw"),
    }
}

/// The band over the table: the header row, the match line and the figures, tinted by the result.
#[component]
fn HeaderBand(header: HeaderCx, run_count: bool) -> impl IntoView {
    let loaded = header.loaded;
    let settings = Services::current().settings;
    let names = Memo::new(move |_| settings.name_display());
    // Tiles built again for a later read of the model show their figures as they are.
    let count_next = StoredValue::new(run_count);
    let result = move || {
        loaded.with(|loaded| loaded.as_ref().and_then(|loaded| result_name(loaded.battle_result)).map(str::to_owned))
    };
    let context = move || {
        let names = names.get();
        loaded.with(|loaded| {
            let loaded = loaded.as_ref()?;
            let (mut context, played_at) = loaded.model.with(|model| (model.context.clone(), model.timestamp));
            if names.is_pseudonym() {
                context.anonymize();
            }
            Some(MatchLine { context, played_at })
        })
    };
    let figures = move || {
        let loaded = loaded.get()?;
        let model = loaded.model.get();
        let hidden = self_stats_hidden(&model.rows);
        // A test ship's own figures stay off the tiles while the table hides them.
        let own = loaded.own_figures.filter(|_| !hidden);
        let own_row = model.rows.iter().find(|row| row.is_self).filter(|_| !hidden);
        let rating = own_row.and_then(|row| BattleRating::new(row.rating_scope, row.personal_rating.clone()));
        let match_contribution = own_row.and_then(|row| row.match_contribution.clone());
        let match_contribution_withheld = model.match_contribution_withheld;
        let (allies, enemies) = figures::team_damage(&model.rows);
        let counting = count_next.get_value();
        count_next.set_value(false);
        Some(AnyView::new(view! {
            StatTiles(
                own = own,
                rating = rating,
                match_contribution = match_contribution,
                match_contribution_withheld = match_contribution_withheld,
                counting = counting
            )
            DamageSplit(allies = allies, enemies = enemies)
        }))
    };

    view! {
        column(class = "wt-rp-band", attr:data-result = result) {
            HeaderRow(header = header)
            MatchContextSlot(line = Signal::derive_local(context))
            row(class = "wt-rp-figures") {{figures}}
        }
    }
}

fn self_stats_hidden(rows: &[PlayerRow]) -> bool {
    rows.iter().any(|row| row.is_self && row.manual_stat_hide_toggle)
}

fn self_is_test_ship(rows: &[PlayerRow]) -> bool {
    rows.iter().any(|row| row.is_self && row.is_test_ship)
}

/// The outcome on the left; the status, render button, Actions menu and chat toggle on the right.
#[component]
fn HeaderRow(header: HeaderCx) -> impl IntoView {
    let HeaderCx { loaded, side, parsing, path, alts, events, .. } = header.clone();
    let on_render = events.with_value(|events| events.on_render);
    let has_results = move || loaded.with(|loaded| loaded.as_ref().is_some_and(|loaded| loaded.raw_results.is_some()));
    let has_chat = move || loaded.with(|loaded| loaded.as_ref().is_some_and(|loaded| loaded.chat.is_some()));
    let outcome = move || loaded.with(|loaded| loaded.as_ref().and_then(|loaded| loaded.battle_result));
    let chat_label = t!("ui-replay-chat").into_owned();
    // The label already names the toggle, so the tip only says why it is off.
    let tip_wanted = RwSignal::new_local(false);
    let tip_open = Signal::derive_local(move || tip_wanted.get() && !has_chat());

    view! {
        row(class = "wt-rp-header") {
            row(class = "wt-rp-header__start") {
                Show(when = move || !has_results()) {
                    Tooltip {
                        TooltipTrigger {
                            row(class = "wt-rp-incomplete", attr:data-testid = "replay-incomplete-results") {
                                AppIcon(glyph = wows_toolkit_icons::Glyph::Info)
                                text {{t!("ui-replay-incomplete_results").into_owned()}}
                            }
                        }
                        TooltipContent {{t!("ui-replay-incomplete_results_tooltip").into_owned()}}
                    }
                }
                {move || outcome().map(|result| AnyView::new(view! { OutcomeBadge(result = result) }))}
            }
            row(class = "wt-rp-header__end") {
                Show(when = move || parsing.get()) {
                    LoadingLine(label = t!("ui-replay-loading").into_owned())
                }
                {on_render.map(|on_render| AnyView::new(view! {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        attr:data-testid = "replay-render",
                        on:click = move |_| on_render.run(RenderRequest { path: path.get_value(), alts: alts.get_untracked() })
                    ) {
                        AppIcon(glyph = wows_toolkit_icons::Glyph::Play) {}
                        {t!("ui-replay-render").into_owned()}
                    }
                }))}
                ActionsMenu(header = header.clone())
                Tooltip(open = Binding::controlled(tip_open, move |on: bool| tip_wanted.set(on))) {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Outline,
                            size = ButtonSize::Sm,
                            class = "wt-rp-chat-toggle",
                            disabled = Signal::derive_local(move || !has_chat()),
                            attr:data-testid = "replay-chat-toggle",
                            attr:data-selected = move || (side.get() == SidePanel::Chat).then(String::new),
                            on:click = move |_| side.update(|side| *side = if *side == SidePanel::Chat { SidePanel::None } else { SidePanel::Chat })
                        ) {
                            AppIcon(glyph = wows_toolkit_icons::Glyph::PanelRight)
                            text {{chat_label}}
                        }
                    }
                    TooltipContent {{t!("ui-replay-no_chat").into_owned()}}
                }
            }
        }
    }
}

/// Win, Loss or Draw with its glyph, coloured by outcome.
#[component]
fn OutcomeBadge(result: BattleResult) -> impl IntoView {
    let (glyph, label) = match result {
        BattleResult::Win(_) => (wows_toolkit_icons::Glyph::Trophy, t!("ui-replay-results-victory")),
        BattleResult::Loss(_) => (wows_toolkit_icons::Glyph::FaceSlightlyFrowning, t!("ui-replay-results-defeat")),
        BattleResult::Draw => (wows_toolkit_icons::Glyph::Equal, t!("ui-replay-results-draw")),
    };
    view! {
        row(class = "wt-rp-outcome", attr:data-result = result_name(Some(result)).map(str::to_owned), attr:data-testid = "replay-outcome") {
            AppIcon(glyph = glyph)
            text {{label.into_owned()}}
        }
    }
}

/// What the line under the header says: which match, and when it was played.
#[derive(Clone, Debug, PartialEq)]
struct MatchLine {
    context: MatchContext,
    played_at: Timestamp,
}

/// The match line, once a battle is read.
#[component]
fn MatchContextSlot(#[prop(into)] line: Signal<Option<MatchLine>, LocalStorage>) -> impl IntoView {
    move || {
        line.get()
            .map(|line| AnyView::new(view! { MatchContextLine(context = line.context, played_at = line.played_at) }))
    }
}

/// Spawns `work` under `owner`, so it outlives the menu or effect that started it and ends with
/// the panel.
fn spawn_in(owner: Option<Owner>, work: impl Future<Output = ()> + 'static) {
    match owner {
        Some(owner) => owner.with(|| spawn_local(work)),
        None => spawn_local(work),
    };
}

/// Flags the rows whose names plausibly appeared in the monitored Twitch channel's chat around
/// the battle. A lookup that finds nothing leaves the rows unflagged.
fn load_twitch_candidates(services: Services, owner: Option<Owner>, model: ArcRwSignal<Rc<ReplayReportModel>>) {
    let Some(pool) = services.settings.pool() else { return };
    let battle_at = model.with_untracked(|model| model.timestamp);
    let start = battle_at.as_second() + (twitch::WINDOW_BEFORE_MINUTES * 60.0) as i64;
    let end = battle_at.as_second() + (twitch::WINDOW_AFTER_MINUTES * 60.0) as i64;

    spawn_in(owner, async move {
        let found = services.on_tokio(async move { query::observations_in_window(&pool, start, end).await }).await;
        let rows = match found {
            Ok(Ok(rows)) => rows,
            Ok(Err(err)) => {
                tracing::warn!("replay panel: the chat lookup failed: {err}");
                return;
            }
            Err(err) => {
                tracing::warn!("replay panel: the chat lookup did not complete: {err}");
                return;
            }
        };
        let observations: Vec<(String, jiff::Timestamp)> = rows
            .into_iter()
            .filter_map(|(login, seen_at)| jiff::Timestamp::from_second(seen_at).ok().map(|seen_at| (login, seen_at)))
            .collect();
        if observations.is_empty() {
            return;
        }

        model.update(|model| *model = edited_model(model, |model| model.populate_twitch_candidates(&observations)));
    });
}

/// Puts on each row the earlier battles in which the player was matched to a Twitch chat login,
/// so a player this battle's chat did not name can still be marked. Read only: the index already
/// keeps the matches of every replay it reads.
fn load_twitch_history(services: Services, owner: Option<Owner>, model: ArcRwSignal<Rc<ReplayReportModel>>) {
    let Some(pool) = services.settings.pool() else { return };
    let (accounts, battle_at) = model.with_untracked(|model| (model.twitch_history_accounts(), model.timestamp));
    if accounts.is_empty() {
        return;
    }

    spawn_in(owner, async move {
        let found = services.on_tokio(async move { query::twitch_history(&pool, &accounts, battle_at).await }).await;
        let history = match found {
            Ok(Ok(history)) => history,
            Ok(Err(err)) => {
                tracing::warn!("replay panel: the Twitch history lookup failed: {err}");
                return;
            }
            Err(err) => {
                tracing::warn!("replay panel: the Twitch history lookup did not complete: {err}");
                return;
            }
        };
        if history.is_empty() {
            return;
        }

        model.update(|model| *model = edited_model(model, |model| model.populate_twitch_history(&history)));
    });
}

/// Runs `effect` now and whenever what it reads changes, for as long as the calling scope lives.
fn follow<T: 'static>(effect: impl FnMut(Option<T>) -> T + 'static) {
    let running = RenderEffect::new(effect);
    on_cleanup_local(move || drop(running));
}

/// What the line puts between its fields.
const SEPARATOR: &str = "-";

/// Who was recording, which match and when it was played, separated by
/// `SEPARATOR`. The date reads as the listing's rows write it, and its hover says how long ago that was.
/// Wraps rather than running off a narrow panel; a separator wraps with the field after it.
#[component]
fn MatchContextLine(context: MatchContext, played_at: Timestamp) -> impl IntoView {
    let MatchContext { clan_tag, player_name, player_account, game_type, version, game_mode, map } = context;
    let mut items: Vec<AnyView> = Vec::new();
    if !player_name.is_empty() {
        let clan = clan_tag.as_deref().and_then(unbracketed).map(str::to_owned);
        let tag = clan_tag.map(|tag| view! { text {{tag}} });
        items.push(AnyView::new(view! {
            row(class = "wt-rp-context__item", attr:data-testid = "replay-match-field") {
                {tag}
                PlayerName(name = player_name, account = player_account, clan = clan)
            }
        }));
    }
    for text in [game_type, version, game_mode, map].into_iter().filter(|text| !text.is_empty()) {
        let separator = (!items.is_empty()).then_some(SEPARATOR);
        items.push(AnyView::new(view! {
            row(class = "wt-rp-context__item", attr:data-testid = "replay-match-field") {
                {separator.map(|separator| view! { text {{separator}} })}
                text {{text}}
            }
        }));
    }
    let date_separator = (!items.is_empty()).then_some(SEPARATOR);
    // Derived rather than stored, so the hover reads the age as it is drawn, not as the panel was.
    let age = Signal::derive_local(move || {
        t!("ui-replay-match_age", age = relative_age_text(played_at, Timestamp::now())).into_owned()
    });
    items.push(AnyView::new(view! {
        row(class = "wt-rp-context__item") {
            {date_separator.map(|separator| view! { text {{separator}} })}
            Tipped(tip = age) {
                text(class = "wt-rp-context__date") {{listed_date_time(played_at)}}
            }
        }
    }));

    view! { row(class = "wt-rp-context", attr:data-testid = "replay-match-context") {{items}} }
}

/// What the Export menu offers, in order.
const EXPORT_FORMATS: [ReplayExportFormat; 3] =
    [ReplayExportFormat::Json, ReplayExportFormat::Cbor, ReplayExportFormat::Csv];

fn export_label(format: ReplayExportFormat) -> String {
    match format {
        ReplayExportFormat::Json => t!("ui-replay-export_results_json").into_owned(),
        ReplayExportFormat::Cbor => t!("ui-replay-export_results_cbor").into_owned(),
        ReplayExportFormat::Csv => t!("ui-replay-export_results_csv").into_owned(),
    }
}

pub fn export_extension(format: ReplayExportFormat) -> &'static str {
    match format {
        ReplayExportFormat::Json => "json",
        ReplayExportFormat::Cbor => "cbor",
        ReplayExportFormat::Csv => "csv",
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not create {path}")]
    Create {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("could not write {path}: {reason}")]
    Write { path: PathBuf, reason: String },
}

/// Writes `match_data` to `path`. JSON and CBOR carry the whole match; CSV one flattened row per
/// vehicle.
pub fn write_export(match_data: &ExportedMatch, path: &Path, format: ReplayExportFormat) -> Result<(), ExportError> {
    let file = std::io::BufWriter::new(
        std::fs::File::create(path).map_err(|source| ExportError::Create { path: path.to_path_buf(), source })?,
    );
    let failed = |reason: String| ExportError::Write { path: path.to_path_buf(), reason };

    match format {
        ReplayExportFormat::Json => serde_json::to_writer(file, match_data).map_err(|err| failed(err.to_string())),
        ReplayExportFormat::Cbor => ciborium::into_writer(match_data, file).map_err(|err| failed(err.to_string())),
        ReplayExportFormat::Csv => {
            let mut writer = csv::WriterBuilder::new().has_headers(true).from_writer(file);
            for vehicle in match_data.vehicles.iter().cloned() {
                writer.serialize(FlattenedVehicle::from(vehicle)).map_err(|err| failed(err.to_string()))?;
            }
            writer.flush().map_err(|err| failed(err.to_string()))
        }
    }
}

/// Builds the match to write, merging ratings that arrived after the parse and stripping
/// debug-only fields outside debug mode.
fn export_for_write(loaded: &Loaded, debug: bool) -> ExportedMatch {
    let mut export = loaded.export.clone();
    loaded.model.with_untracked(|model| {
        let ratings: HashMap<_, _> =
            model.rows.iter().filter_map(|row| Some((row.db_id, row.personal_rating.as_ref()?))).collect();
        export.populate_personal_ratings(&ratings);
    });
    if debug { export } else { export.stripped() }
}

/// Asks where to write the match and writes it.
fn export_match(loaded: &Loaded, format: ReplayExportFormat, debug: bool, cx: ExportCx) {
    let export = export_for_write(loaded, debug);
    let asked = wows_toolkit_services::dialog::save_file(
        Some(&t!("ui-replay-export_results_title")),
        &format!("{}.{}", loaded.export_stem, export_extension(format)),
        None,
    );
    let shell = cx.shell;
    spawn_in(cx.owner, async move {
        let path = match asked.await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(err) => {
                shell.toasts().failed(t!("ui-dialogs-file_dialog_failed", reason = err).into_owned());
                return;
            }
        };
        match short_job(move || write_export(&export, &path, format)).flattened().await {
            Ok(()) => {
                shell.toasts().ok(t!("ui-replay-results_exported").into_owned());
            }
            Err(err) => {
                tracing::warn!("replay export failed: {err}");
                shell.toasts().failed(err.to_string());
            }
        }
    });
}

/// Everything that is not flipped back and forth, in sections.
#[component]
fn ActionsMenu(header: HeaderCx) -> impl IntoView {
    let HeaderCx { loaded, side, debug, alts, add_alt, export, path, .. } = header;
    let shell = export.shell;
    let export = StoredValue::new_local(export);
    let is_test_ship = move || {
        loaded.with(|loaded| {
            loaded.as_ref().is_some_and(|loaded| loaded.model.with(|model| self_is_test_ship(&model.rows)))
        })
    };
    let hidden = move || {
        loaded.with(|loaded| {
            loaded.as_ref().is_some_and(|loaded| loaded.model.with(|model| self_stats_hidden(&model.rows)))
        })
    };
    let set_hidden = UnsyncCallback::new(move |hide: bool| {
        let Some(loaded) = loaded.get_untracked() else { return };
        loaded.model.update(|model| {
            *model = edited_model(model, |model| {
                if let Some(row) = model.rows.iter_mut().find(|row| row.is_self) {
                    row.manual_stat_hide_toggle = hide;
                }
            });
        });
    });
    let alt_label = move || match alts.with(Vec::len) {
        0 => t!("ui-replay-load_alt_perspective").into_owned(),
        merged => format!("{} ({merged})", t!("ui-replay-load_alt_perspective")),
    };
    let exports = move || {
        EXPORT_FORMATS
            .into_iter()
            .map(|format| {
                AnyView::new(view! {
                    MenuItem(
                        disabled = Signal::derive_local(move || loaded.with(Option::is_none)),
                        attr:data-testid = format!("replay-export-{}", export_extension(format)),
                        on_select = UnsyncCallback::new(move |()| {
                            if let Some(loaded) = loaded.get_untracked() {
                                export_match(&loaded, format, debug.get_untracked(), export.get_value());
                            }
                        })
                    ) {{export_label(format)}}
                })
            })
            .collect::<Vec<_>>()
    };
    let no_chat =
        Signal::derive_local(move || loaded.with(|loaded| loaded.as_ref().is_none_or(|loaded| loaded.chat.is_none())));
    let save_chat = UnsyncCallback::new(move |()| {
        let Some(loaded) = loaded.get_untracked() else { return };
        let Some(messages) = loaded.chat.as_deref() else { return };
        let ExportCx { owner, shell } = export.get_value();
        spawn_in(owner, chat::save_to_file(shell, chat::transcript(messages), &loaded.title));
    });
    let Services { game_data, settings, .. } = Services::current();
    let copy_chat = UnsyncCallback::new(move |()| {
        let Some(loaded) = loaded.get_untracked() else { return };
        let Some(messages) = loaded.chat.as_ref() else { return };
        chat::copy_log(shell, &chat::shown_messages(messages, settings.name_display_untracked()));
    });
    let load_alt = UnsyncCallback::new(move |()| add_alt());
    let open_timeline = UnsyncCallback::new(move |()| side.set(SidePanel::Timeline));
    let no_timeline = Signal::derive_local(move || loaded.with(Option::is_none) || game_data.cache().is_none());
    let in_game_blocked = Signal::derive_local(move || files::in_game_block(shell));
    let open_in_game = UnsyncCallback::new(move |()| files::ask_to_open_in_game(shell, path.get_value()));
    let in_game_reason = move || {
        in_game_blocked.get().map(|block| {
            AnyView::new(view! {
                MenuLabel(attr:data-testid = "replay-open-in-game-unavailable") {{block.reason()}}
            })
        })
    };
    let no_game_data = Signal::derive_local(move || game_data.cache().is_none());
    let show_controls = UnsyncCallback::new(move |()| controls::show(shell));
    let debug_items = move || {
        if !debug.get() {
            return None;
        }
        let has_results = loaded.with(|loaded| loaded.as_ref().is_some_and(|loaded| loaded.raw_results.is_some()));
        let has_mapped = loaded.with(|loaded| loaded.as_ref().is_some_and(|loaded| loaded.mapped_results.is_some()));
        let items: Vec<AnyView> = [
            (SidePanel::RawMetadata, "ui-replay-debug-raw_metadata", true),
            (SidePanel::RawResults, "ui-replay-debug-raw_results", has_results),
            (SidePanel::MappedResults, "ui-replay-debug-mapped_results", has_mapped),
        ]
        .into_iter()
        .map(|(which, label, enabled)| {
            AnyView::new(view! {
                MenuCheckboxItem(
                    checked = Binding::controlled(Signal::derive_local(move || side.get() == which), |_| {}),
                    disabled = !enabled,
                    on_change = UnsyncCallback::new(move |_| side.update(|side| *side = if *side == which { SidePanel::None } else { which }))
                ) {{t!(label).into_owned()}}
            })
        })
        .collect();
        Some(AnyView::new(view! {
            MenuSeparator()
            MenuLabel(class = "wt-rp-menu-heading") {{t!("ui-replay-section_debug").into_owned()}}
            {items}
        }))
    };

    view! {
        DropdownMenu {
            DropdownMenuTrigger(variant = ButtonVariant::Outline, size = ButtonSize::Sm, attr:data-testid = "replay-actions") {
                {t!("ui-replay-actions").into_owned()}
            }
            DropdownMenuContent {
                MenuLabel(class = "wt-rp-menu-heading") {{t!("ui-replay-section_match").into_owned()}}
                MenuItem(attr:data-testid = "replay-load-alt", on_select = load_alt) {
                    AppIcon(glyph = wows_toolkit_icons::Glyph::FolderOpen) {}
                    {alt_label}
                }
                MenuItem(attr:data-testid = "replay-timeline-open", disabled = no_timeline, on_select = open_timeline) {
                    AppIcon(glyph = wows_toolkit_icons::Glyph::Clock) {}
                    {t!("ui-replay-timeline").into_owned()}
                }
                MenuItem(
                    attr:data-testid = "replay-open-in-game",
                    disabled = Signal::derive_local(move || in_game_blocked.get().is_some()),
                    on_select = open_in_game
                ) {
                    AppIcon(glyph = wows_toolkit_icons::Glyph::Rocket) {}
                    {t!("ui-replay-context-open_in_game").into_owned()}
                }
                {in_game_reason}
                MenuItem(inset = true, attr:data-testid = "replay-show-controls", disabled = no_game_data, on_select = show_controls) {
                    {t!("ui-replay-context-show_replay_controls").into_owned()}
                }
                Show(when = is_test_ship) {
                    MenuCheckboxItem(
                        checked = Binding::controlled(Signal::derive_local(hidden), |_| {}),
                        attr:data-testid = "replay-hide-my-stats",
                        on_change = set_hidden
                    ) {{t!("ui-replay-hide_my_stats").into_owned()}}
                }
                MenuSeparator()
                MenuLabel(class = "wt-rp-menu-heading") {{t!("ui-replay-section_export").into_owned()}}
                MenuItem(attr:data-testid = "replay-save-chat", disabled = no_chat, on_select = save_chat) {
                    {t!("ui-replay-export_chat_save").into_owned()}
                }
                MenuItem(attr:data-testid = "replay-copy-chat", disabled = no_chat, on_select = copy_chat) {
                    {t!("ui-replay-export_chat_copy").into_owned()}
                }
                {exports}
                {debug_items}
            }
        }
    }
}

/// What the side panel's timeline reads its battle through.
#[derive(Clone, Copy)]
struct TimelineSlot {
    state: TimelineState,
    path: StoredValue<PathBuf>,
    alts: RwSignal<Vec<PathBuf>, LocalStorage>,
}

/// The side panel's caption over what it shows. A row's metadata and the timeline are opened from
/// menus, which open rather than toggle, so those panels have a close button of their own.
#[component]
fn SideContent(
    kind: RwSignal<SidePanel, LocalStorage>,
    side: RwSignal<SidePanel, LocalStorage>,
    loaded: Signal<Option<Rc<Loaded>>, LocalStorage>,
    player_metadata: RwSignal<Option<Rc<String>>, LocalStorage>,
    timeline: TimelineSlot,
    chat_collapsed: Signal<bool, LocalStorage>,
    chat_count: Signal<usize, LocalStorage>,
) -> impl IntoView {
    let services = Services::current();
    let settings = services.settings;
    let game_data = services.game_data;
    let names = Memo::new(move |_| settings.name_display());
    let title = move || kind.get().title_key().map(|key| t!(key).into_owned()).unwrap_or_default();
    let close_label = StoredValue::new(t!("ui-replay-close_side_panel").into_owned());
    let content = move || {
        let loaded = loaded.get()?;
        match kind.get() {
            SidePanel::None => None,
            SidePanel::Chat => {
                let messages = loaded.chat.clone()?;
                let names = names.get();
                Some(AnyView::new(
                    view! { ChatPanel(messages = messages, names = names, title = loaded.title.clone()) },
                ))
            }
            SidePanel::RawMetadata => Some(raw(Rc::clone(&loaded.raw_metadata))),
            SidePanel::RawResults => loaded.raw_results.clone().map(raw),
            SidePanel::MappedResults => loaded.mapped_results.clone().map(raw),
            SidePanel::RawPlayerMetadata => player_metadata.get().map(raw),
            SidePanel::Timeline => {
                let cache = game_data.cache()?;
                // Read through the recordings merged now, so adding one reads the events again.
                let source = TimelineSource {
                    path: timeline.path.get_value(),
                    alts: timeline.alts.get(),
                    map: loaded.model.with_untracked(|model| model.map.clone()),
                };
                let read: ReadEvents = Arc::new(move |source: &TimelineSource| {
                    minimap_preview::extract_merged_timeline(&source.path, &source.alts, &cache)
                        .map_err(|err| err.to_string())
                });
                let names = names.get();
                Some(AnyView::new(
                    view! { TimelinePanel(state = timeline.state, source = source, read = read, names = names) },
                ))
            }
        }
    };
    let closable = move || matches!(kind.get(), SidePanel::RawPlayerMetadata | SidePanel::Timeline);

    view! {
        column(class = "wt-rp-side", attr:data-testid = "replay-side-panel") {
            row(class = "wt-rp-side__head") {
                if move || kind.get() == SidePanel::Chat {
                    ChatDisclosure(collapsed = chat_collapsed, count = chat_count)
                } else {
                    text(class = "wt-rp-side__title") {{title}}
                }
                Show(when = closable) {
                    Tooltip {
                        TooltipTrigger {
                            Button(
                                variant = ButtonVariant::Ghost,
                                size = ButtonSize::IconSm,
                                attr:data-testid = "replay-side-panel-close",
                                a11y:label = close_label.get_value(),
                                on:click = move |_| side.set(SidePanel::None)
                            ) {
                                AppIcon(glyph = wows_toolkit_icons::Glyph::PanelRightClose)
                            }
                        }
                        TooltipContent {{close_label.get_value()}}
                    }
                }
            }
            {content}
        }
    }
}

fn raw(content: Rc<String>) -> AnyView {
    AnyView::new(view! { RawJsonPanel(content = content) })
}
