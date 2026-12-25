//! A replay's in-game chat: sender coloured by team relation, clan tag by its league colour fitted
//! to the palette's rows, message by channel, and a copy button revealed on hover.

use std::rc::Rc;

use landaire_ui::Rgb;
use landaire_ui::TooltipContentProps;
use landaire_ui::TooltipProps;
use landaire_ui::TooltipTriggerProps;
use wows_core::pseudonym::NameDisplay;
use wows_replays::analyzer::battle_controller::ChatChannel;
use wows_replays::types::Relation;
use wows_toolkit_replay_data::model::ChatMessage;
use wows_toolkit_replay_data::model::ClanColor;
use wows_toolkit_viewmodel::settings::ThemeChoice;
use wt_translations::t;
use zgui::component;
use zgui::reactive::LocalStorage;
use zgui::reactive::Signal;
use zgui::reactive::prelude::Get;
use zgui::reactive::use_local_context;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::Attrs;
use zgui::view::ClassName;
use zgui::view::CustomPropertyName;
use zgui::view::IntoView;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::ScrollAreaProps;
use zgui_ui_icons::IconProps;
use zgui_ui_icons::set::chevron::CHEVRON_DOWN;
use zgui_ui_icons::set::chevron::CHEVRON_RIGHT;

use crate::icons::AppIconProps;
use crate::long_job::short_job;
use crate::player_name::PlayerNameProps;
use crate::services::Services;
use crate::shell::Appearance;
use crate::shell::Shell;
use crate::theme::palette_choice;
use crate::theme::with_clan_league_ink;

/// A sender's name colour.
fn relation_color(relation: Relation) -> &'static str {
    if relation.is_self() {
        "var(--wt-color-text-strong)"
    } else if relation.is_ally() {
        "var(--wt-color-win)"
    } else {
        "var(--wt-color-loss)"
    }
}

/// A message's sender colour: by relation, dimmed when the sender has none.
pub fn sender_color(relation: Option<Relation>) -> &'static str {
    relation.map_or("var(--wt-color-text-dim)", relation_color)
}

/// A message body's colour, by channel.
pub fn channel_color(channel: &ChatChannel) -> &'static str {
    match channel {
        ChatChannel::Division => "var(--wt-color-chat-division)",
        ChatChannel::Global => "var(--wt-color-text-strong)",
        ChatChannel::Team => "var(--wt-color-chat-team)",
        ChatChannel::System | ChatChannel::Unknown(_) => "var(--wt-color-chat-other)",
    }
}

/// The clan tag's colour: its league colour fitted to the rows of the palette on screen, else the
/// team relation's colour.
fn clan_ink(color: ClanColor, theme: Signal<landaire_ui::ThemeChoice, LocalStorage>) -> Attrs {
    let attrs = Attrs::new().class_toggle(ClassName::new("wt-rp-chat__clan"), true);
    match color {
        ClanColor::League(rgb) => with_clan_league_ink(attrs, theme, Rgb::new(rgb)),
        ClanColor::Relation(relation) => {
            let color = relation_color(relation);
            attrs
                .custom_property(CustomPropertyName::new("wt-clan-light"), move || Some(color.to_owned()))
                .custom_property(CustomPropertyName::new("wt-clan-dark"), move || Some(color.to_owned()))
        }
    }
}

/// One message on the clipboard: `"[clan] sender (Channel): message"`, the clan left off for a
/// clanless sender.
pub fn copy_text(message: &ChatMessage) -> String {
    match &message.clan_tag {
        Some(clan) => format!("[{clan}] {} ({:?}): {}", message.sender_name, message.channel, message.message),
        None => format!("{} ({:?}): {}", message.sender_name, message.channel, message.message),
    }
}

/// The whole log, one message per line in the copy button's format.
pub fn transcript(messages: &[ChatMessage]) -> String {
    messages.iter().map(copy_text).collect::<Vec<_>>().join("\n")
}

/// The log with its senders named as `names` shows them.
pub fn shown_messages(messages: &Rc<[ChatMessage]>, names: NameDisplay) -> Rc<[ChatMessage]> {
    match names {
        NameDisplay::Real => Rc::clone(messages),
        NameDisplay::Pseudonym => messages
            .iter()
            .cloned()
            .map(|mut message| {
                message.anonymize();
                message
            })
            .collect(),
    }
}

/// Copies the whole log and says so.
pub fn copy_log(shell: Shell, messages: &[ChatMessage]) {
    shell.copy_text(transcript(messages));
    shell.toasts().ok(t!("ui-replay-chat_copied").into_owned());
}

/// The chat's caption, which folds the chat away to itself and back. The fold is a stored replay
/// setting, and the folded caption counts the messages it hides.
#[component]
pub fn ChatDisclosure(collapsed: Signal<bool, LocalStorage>, count: Signal<usize, LocalStorage>) -> impl IntoView {
    let settings = Services::current().settings;
    let chevron = Signal::derive_local(move || if collapsed.get() { CHEVRON_RIGHT } else { CHEVRON_DOWN });
    let count = move || if collapsed.get() { count.get().to_string() } else { String::new() };

    view! {
        Button(
            variant = ButtonVariant::Ghost,
            size = ButtonSize::Sm,
            class = "wt-rp-chat-disclosure",
            attr:data-testid = "replay-chat-disclosure",
            a11y:expanded = move || !collapsed.get(),
            on:click = move |_| settings.edit_replay(|replay| replay.chat_collapsed = !replay.chat_collapsed)
        ) {
            Icon(icon = chevron)
            text(class = "wt-rp-side__title") {{t!("ui-replay-game_chat").into_owned()}}
            text(class = "wt-rp-dim wt-rp-chat-disclosure__count") {{count}}
        }
    }
}

/// One replay's chat log. Only built for a replay with chat; `title` names a saved log. Rows and
/// copies read the names as `names` shows them; a saved log keeps the real ones.
#[component]
pub fn ChatPanel(messages: Rc<[ChatMessage]>, names: NameDisplay, title: String) -> impl IntoView {
    let shell = Shell::current();
    let appearance = use_local_context::<Appearance>();
    let theme = Signal::derive_local(move || {
        palette_choice(appearance.map_or(ThemeChoice::System, |appearance| appearance.shown_theme()))
    });
    let shown = shown_messages(&messages, names);
    let rows: Vec<AnyView> = shown.iter().map(|message| message_row(message, shell, theme)).collect();
    let all = shown;
    let saved = Rc::clone(&messages);

    let title = Rc::<str>::from(title);

    view! {
        column(class = "wt-rp-chat", attr:data-testid = "replay-chat") {
            row(class = "wt-rp-chat__toolbar") {
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    attr:data-testid = "chat-copy-all",
                    on:click = move |_| copy_log(shell, &all)
                ) {
                    AppIcon(glyph = wows_toolkit_icons::Glyph::Copy)
                    text {{t!("ui-replay-chat_copy_all").into_owned()}}
                }
                Button(
                    variant = ButtonVariant::Outline,
                    size = ButtonSize::Sm,
                    attr:data-testid = "chat-save",
                    on:click = move |_| {
                        spawn_local(save_to_file(shell, transcript(&saved), &title));
                    }
                ) {
                    {t!("ui-replay-chat_save_to_file").into_owned()}
                }
            }
            ScrollArea(class = "wt-rp-chat__log") {
                column {{rows}}
            }
        }
    }
}

fn message_row(message: &ChatMessage, shell: Shell, theme: Signal<landaire_ui::ThemeChoice, LocalStorage>) -> AnyView {
    let clan = message
        .clan_tag
        .clone()
        .zip(message.clan_color)
        .map(|(tag, color)| (format!("[{tag}]"), clan_ink(color, theme)));
    let sender = message.sender_name.clone();
    let account = message.sender_account;
    let clan_tag = message.clan_tag.clone();
    let sender_color = sender_color(message.sender_relation);
    let body = message.message.clone();
    let body_color = channel_color(&message.channel);
    let copied = copy_text(message);
    let copy_label = t!("ui-replay-copy_message").into_owned();
    let copy_tip = copy_label.clone();

    AnyView::new(view! {
        box(class = "wt-rp-chat__row", attr:data-testid = "chat-row") {
            column(class = "wt-rp-chat__text") {
                row(class = "wt-rp-chat__who") {
                    {clan.map(|(tag, ink)| view! { text({..ink}) {{tag}} })}
                    row(class = "wt-rp-chat__sender") {
                        PlayerName(name = sender, account = account, clan = clan_tag, style:color = sender_color)
                        text(style:color = sender_color) {":"}
                    }
                }
                text(class = "wt-rp-chat__body", style:color = body_color) {{body}}
            }
            box(class = "wt-rp-chat__copy") {
                Tooltip {
                    TooltipTrigger {
                        Button(
                            variant = ButtonVariant::Ghost,
                            size = ButtonSize::IconSm,
                            attr:data-testid = "chat-copy",
                            a11y:label = copy_label.clone(),
                            on:click = move |_| {
                                shell.copy_text(copied.clone());
                                shell.toasts().ok(t!("ui-replay-chat_copied").into_owned());
                            }
                        ) {
                            AppIcon(glyph = wows_toolkit_icons::Glyph::Copy)
                        }
                    }
                    TooltipContent {{copy_tip.clone()}}
                }
            }
        }
    })
}

/// Asks where to write the log, writes it there and says how it went. The dialog opens at once.
pub fn save_to_file(shell: Shell, transcript: String, title: &str) -> impl Future<Output = ()> + use<> {
    let asked = wows_toolkit_services::dialog::save_file(
        Some(t!("ui-replay-chat_save_title").as_ref()),
        &format!("{title} - Game Chat.txt"),
        None,
    );
    async move {
        let path = match asked.await {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(err) => {
                shell.toasts().failed(t!("ui-dialogs-file_dialog_failed", reason = err).into_owned());
                return;
            }
        };
        let shown = path.display().to_string();
        match short_job(move || std::fs::write(&path, transcript)).flattened().await {
            Ok(()) => {
                shell.toasts().ok(t!("ui-replay-chat_saved", path = shown).into_owned());
            }
            Err(err) => {
                tracing::warn!("replay chat: the log was not saved: {err}");
                shell.toasts().failed(t!("ui-replay-chat_save_failed", error = err).into_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use wows_replays::analyzer::battle_controller::ChatChannel;
    use wows_replays::types::Relation;
    use wows_toolkit_replay_data::model::ChatMessage;

    use super::channel_color;
    use super::copy_text;
    use super::sender_color;
    use super::transcript;

    fn message(clan: Option<&str>, channel: ChatChannel) -> ChatMessage {
        ChatMessage {
            clock: Default::default(),
            sender_relation: Some(Relation::new(1)),
            sender_account: None,
            sender_name: "Sender".to_owned(),
            channel,
            message: "gl hf".to_owned(),
            clan_tag: clan.map(str::to_owned),
            clan_color: None,
        }
    }

    /// The clipboard line carries the clan only when the sender has one.
    #[test]
    fn a_copied_message_names_its_clan_only_when_there_is_one() {
        assert_eq!(copy_text(&message(Some("WG"), ChatChannel::Team)), "[WG] Sender (Team): gl hf");
        assert_eq!(copy_text(&message(None, ChatChannel::Global)), "Sender (Global): gl hf");
    }

    /// The transcript is the copied lines, one per message.
    #[test]
    fn the_transcript_is_one_line_per_message() {
        let messages = [message(None, ChatChannel::Team), message(Some("WG"), ChatChannel::Global)];
        assert_eq!(transcript(&messages), "Sender (Team): gl hf\n[WG] Sender (Global): gl hf");
    }

    /// Each relation and channel takes its own colour, and a sender with no relation is dimmed.
    #[test]
    fn senders_and_channels_are_coloured_apart() {
        assert_eq!(sender_color(None), "var(--wt-color-text-dim)");
        assert_ne!(sender_color(Some(Relation::new(0))), sender_color(Some(Relation::new(2))));
        assert_ne!(channel_color(&ChatChannel::Team), channel_color(&ChatChannel::Division));
        assert_eq!(channel_color(&ChatChannel::System), channel_color(&ChatChannel::Unknown("x".into())));
    }
}
