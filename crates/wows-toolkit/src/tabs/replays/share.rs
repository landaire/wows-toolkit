//! Sharing one replay as an interactive render on ShipBuilds: a dialog that asks whether the
//! players are named, the upload, then the link, copied and offered to open.

use std::path::PathBuf;

use landaire_ui::Notice;
use landaire_ui::ToastKey;
use wows_toolkit_services::share::ShareError;
use wows_toolkit_viewmodel::upload::share::ShareNames;
use wows_toolkit_viewmodel::upload::share::ShareRefusal;
use wows_toolkit_viewmodel::upload::share::ShareResponse;
use wows_toolkit_viewmodel::upload::share::ShareStatus;
use wt_translations::t;
use zgui::css;
use zgui::reactive::RwSignal;
use zgui::reactive::StoredValue;
use zgui::reactive::prelude::GetUntracked;
use zgui::reactive::prelude::GetValue;
use zgui::task::spawn_local;
use zgui::view;
use zgui::view::AnyView;
use zgui::view::NodeRef;
use zgui::view::install_stylesheet;
use zgui_ui::AlertDialogActionProps;
use zgui_ui::AlertDialogCancelProps;
use zgui_ui::AlertDialogContentProps;
use zgui_ui::AlertDialogDescriptionProps;
use zgui_ui::AlertDialogFooterProps;
use zgui_ui::AlertDialogHeaderProps;
use zgui_ui::AlertDialogProps;
use zgui_ui::AlertDialogTitleProps;
use zgui_ui::CheckboxProps;
use zgui_ui::Checked;
use zgui_ui::LabelProps;

use crate::desktop;
use crate::shell::Shell;
use crate::tabs::replays::browser::proxy_url;
use crate::tabs::replays::workspace::ReplayWorkspace;

const SHEET: &str = "wt-replay-share";

const CSS: &str = css!(".wt-replay-share__check { display: flex; align-items: center; gap: 8px; }");

/// Asks how the players are named, then shares the replay at `path`.
pub fn ask(workspace: ReplayWorkspace, path: PathBuf) {
    let shell = workspace.shell;
    shell.dialogs.open(move |handle| {
        install_stylesheet(SHEET, CSS);
        let open = RwSignal::new_local(true);
        let anonymize = RwSignal::new_local(Checked::No);
        let path = StoredValue::new_local(path.clone());
        let (control, name) = (NodeRef::new(), NodeRef::new());
        let share = move || {
            let names = if anonymize.get_untracked().is_checked() { ShareNames::Pseudonym } else { ShareNames::Real };
            upload(workspace, path.get_value(), names);
        };
        AnyView::new(view! {
            AlertDialog(open = open, on_open_change = handle.on_open_change()) {
                AlertDialogContent(attr:data-testid = "replay-share") {
                    AlertDialogHeader {
                        AlertDialogTitle {{t!("ui-replay-context-share_on_shipbuilds").into_owned()}}
                        AlertDialogDescription {{t!("ui-replay-share-description").into_owned()}}
                    }
                    row(class = "wt-replay-share__check") {
                        Checkbox(checked = anonymize, node_ref = control, labelled_by = name, attr:data-testid = "replay-share-anonymize")
                        Label(node_ref = name, control = control) {{t!("ui-replay-share-anonymize").into_owned()}}
                    }
                    AlertDialogFooter {
                        AlertDialogCancel {{t!("ui-buttons-cancel").into_owned()}}
                        AlertDialogAction(attr:data-testid = "replay-share-confirm", on:click = move |_| share()) {
                            {t!("ui-replay-share-share").into_owned()}
                        }
                    }
                }
            }
        })
    });
}

/// Uploads the replay and says what came of it. The upload belongs to the tab rather than the
/// dialog, which closes as it starts.
fn upload(workspace: ReplayWorkspace, path: PathBuf, names: ShareNames) {
    let shell = workspace.shell;
    let services = workspace.services;
    let key = ToastKey::new(format!("replay-share:{}", path.display()));
    shell.toasts().show(Notice::info(t!("ui-replay-share-uploading").into_owned()).keyed(key.clone()).sticky());
    let proxy = proxy_url(services);

    workspace.under_tab(|| {
        spawn_local(async move {
            let shared = services
                .on_tokio(async move {
                    wows_toolkit_services::share::share(crate::http::USER_AGENT, &proxy, &path, names).await
                })
                .await;
            let Some(toasts) = shell.try_toasts() else { return };
            toasts.withdraw(&key);
            match shared {
                Ok(Ok(shared)) => announce(shell, shared),
                Ok(Err(err)) => {
                    tracing::warn!("replays: the replay was not shared: {err:?}");
                    toasts.failed(refusal_text(&err));
                }
                Err(err) => {
                    toasts.failed(t!("ui-replay-share-failed", error = error_text(&err)).into_owned());
                }
            }
        });
    });
}

/// Copies the link of a share and offers to open it. A render that already failed is reported
/// instead of copied.
fn announce(shell: Shell, shared: ShareResponse) {
    let url = shared.share_url.as_str().to_owned();
    let notice = match shared.share_status {
        ShareStatus::Pending | ShareStatus::Ready => {
            shell.copy_text(url.clone());
            Notice::ok(t!("ui-replay-share-link_copied", url = url.clone()).into_owned())
        }
        ShareStatus::Failed => Notice::warn(t!("ui-replay-share-render_failed").into_owned()),
    };
    shell.toasts().show(notice.action(t!("ui-replay-share-open").into_owned(), move || desktop::open_url(&url)));
}

fn refusal_text(err: &ShareError) -> String {
    match err {
        ShareError::Refused(ShareRefusal::TooLarge) => t!("ui-replay-share-too_large").into_owned(),
        ShareError::Refused(ShareRefusal::Unreadable { reason }) => {
            t!("ui-replay-share-unreadable", reason = reason.clone()).into_owned()
        }
        ShareError::Refused(ShareRefusal::RateLimited) => t!("ui-replay-share-rate_limited").into_owned(),
        ShareError::Refused(ShareRefusal::QueueFull { retry_after: Some(wait) }) => {
            t!("ui-replay-share-queue_full", seconds = wait.as_secs()).into_owned()
        }
        ShareError::Refused(ShareRefusal::QueueFull { retry_after: None }) => {
            t!("ui-replay-share-queue_full_later").into_owned()
        }
        ShareError::Refused(ShareRefusal::Http { .. })
        | ShareError::Read(_)
        | ShareError::Client(_)
        | ShareError::Transport(_)
        | ShareError::Decode(_) => t!("ui-replay-share-failed", error = error_text(err)).into_owned(),
    }
}

/// `err` and each error under it, so a transport failure says what failed.
fn error_text(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}
