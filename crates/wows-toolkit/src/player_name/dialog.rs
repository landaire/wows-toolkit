//! The dialog that sets the reader's nickname and note for a player.

use wows_replays::types::AccountId;
use wows_toolkit_viewmodel::player_tracker::annotations::AnnotationEdit;
use wows_toolkit_viewmodel::player_tracker::annotations::PlayerIdentity;
use wt_translations::t;
use zgui::component;
use zgui::reactive::LocalStorage;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::GetValue;
use zgui::reactive::prelude::WithUntracked;
use zgui::reactive::prelude::WithValue;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::EventCx;
use zgui::view::IntoView;
use zgui::view::NodeRef;
use zgui::view::events;
use zgui::vocab::Key;
use zgui::vocab::NamedKey;
use zgui_ui::ButtonProps;
use zgui_ui::ButtonSize;
use zgui_ui::ButtonVariant;
use zgui_ui::DialogContentProps;
use zgui_ui::DialogFooterProps;
use zgui_ui::DialogHeaderProps;
use zgui_ui::DialogTitleProps;
use zgui_ui::InputProps;
use zgui_ui::TextareaProps;

use crate::services::PlayerAnnotations;
use crate::shell::DialogHandle;
use crate::shell::HostedDialogProps;
use crate::shell::Shell;
use crate::shell::focus_when_bound;

/// Which field the dialog puts the keyboard on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AnnotationField {
    Nickname,
    Note,
}

/// Opens the dialog for `account`, with the keyboard on `field`. `identity` names the tracker row
/// a first annotation creates.
pub(super) fn open_annotation_dialog(
    shell: Shell,
    annotations: PlayerAnnotations,
    account: AccountId,
    identity: PlayerIdentity,
    field: AnnotationField,
) {
    shell.dialogs.open(move |handle| {
        let identity = identity.clone();
        AnyView::new(view! {
            AnnotationDialog(handle = handle, annotations = annotations, account = account, identity = identity, field = field)
        })
    });
}

#[component]
fn AnnotationDialog(
    handle: DialogHandle,
    annotations: PlayerAnnotations,
    account: AccountId,
    identity: PlayerIdentity,
    field: AnnotationField,
) -> impl IntoView {
    let opened = annotations.with_untracked(|annotations| annotations.get(&account).cloned()).unwrap_or_default();
    // An absent nickname or note opens on an empty field.
    let nickname: RwSignal<String, LocalStorage> = RwSignal::new_local(opened.nickname.clone().unwrap_or_default());
    let note: RwSignal<String, LocalStorage> = RwSignal::new_local(opened.note.clone().unwrap_or_default());
    let opened = StoredValue::new(opened);
    let title = StoredValue::new(t!("ui-player_tracker-annotation_title", name = identity.name.as_str()).into_owned());
    let identity = StoredValue::new(identity);

    let nickname_node = NodeRef::new();
    let note_node = NodeRef::new();
    focus_when_bound(match field {
        AnnotationField::Nickname => nickname_node,
        AnnotationField::Note => note_node,
    });

    // Only the fields typed in are written: one left as it opened must not put that copy over an
    // edit made elsewhere while the dialog was open.
    let save = move || {
        let edits = [
            nickname.with_untracked(|text| AnnotationEdit::nickname(text)),
            note.with_untracked(|text| AnnotationEdit::note(text)),
        ];
        for edit in edits {
            if !opened.with_value(|opened| opened.holds(&edit)) {
                annotations.edit(account, identity.get_value(), edit);
            }
        }
        handle.close();
    };
    let save_on_enter = move |ev: &mut EventCx<'_, events::KeyDown>| {
        if ev.key == Key::Named(NamedKey::Enter) {
            save();
        }
    };

    view! {
        HostedDialog(handle = handle) {
            DialogContent(attr:data-testid = "player-annotation-dialog") {
                DialogHeader {
                    DialogTitle {{title.get_value()}}
                }
                column(style = "gap: 8px; min-width: 320px") {
                    Input(
                        value = nickname,
                        node_ref = nickname_node,
                        placeholder = t!("ui-player_tracker-nickname_hint").into_owned(),
                        label = t!("ui-player_tracker-nickname_hint").into_owned(),
                        attr:data-testid = "player-annotation-nickname",
                        on:key_down = save_on_enter
                    )
                    Textarea(
                        value = note,
                        node_ref = note_node,
                        placeholder = t!("ui-player_tracker-notes_hint").into_owned(),
                        label = t!("ui-player_tracker-notes_hint").into_owned(),
                        attr:data-testid = "player-annotation-note",
                        on:key_down = move |ev: &mut EventCx<'_, events::KeyDown>| {
                            // Enter alone starts a new line.
                            if ev.key == Key::Named(NamedKey::Enter) && ev.modifiers.primary() {
                                ev.prevent_default();
                                save();
                            }
                        }
                    )
                }
                DialogFooter {
                    Button(
                        variant = ButtonVariant::Outline,
                        size = ButtonSize::Sm,
                        attr:data-testid = "player-annotation-cancel",
                        on:click = move |_| handle.close()
                    ) {
                        {t!("ui-buttons-cancel").into_owned()}
                    }
                    Button(
                        size = ButtonSize::Sm,
                        attr:data-testid = "player-annotation-save",
                        on:click = move |_| save()
                    ) {
                        {t!("ui-player_tracker-save_annotation").into_owned()}
                    }
                }
            }
        }
    }
}
