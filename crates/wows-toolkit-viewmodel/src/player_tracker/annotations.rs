//! What the reader wrote about other players: a nickname shown in place of the
//! in-game name, and a note. Both are columns of the tracker's `tracked_player`
//! rows, so the tracker and every view that shows a player read the same copy.

use std::borrow::Cow;
use std::collections::HashMap;

use sqlx::SqlitePool;
use wows_core::pseudonym::NameDisplay;
use wows_replays::types::AccountId;
use wows_toolkit_config::tracker;

use crate::player_tracker::store;
use crate::player_tracker::tracked::Pending;
use crate::player_tracker::tracked::TrackedPlayer;

/// What the reader wrote about one account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerAnnotation {
    pub nickname: Option<String>,
    pub note: Option<String>,
}

impl PlayerAnnotation {
    /// `None` for a row that carries neither a nickname nor a note.
    fn from_row(row: tracker::TrackedPlayerRow) -> Option<Self> {
        let annotation = Self { nickname: row.nickname, note: trimmed_text(&row.notes) };

        (!annotation.is_empty()).then_some(annotation)
    }

    pub fn is_empty(&self) -> bool {
        self.nickname.is_none() && self.note.is_none()
    }

    /// The nickname to show in place of the in-game name. `None` under
    /// pseudonyms as well: a nickname usually says who the player is.
    pub fn shown_nickname(&self, names: NameDisplay) -> Option<&str> {
        self.nickname.as_deref().filter(|_| !names.is_pseudonym())
    }

    /// Whether this already holds what `edit` asks for.
    pub fn holds(&self, edit: &AnnotationEdit) -> bool {
        match edit {
            AnnotationEdit::Nickname(nickname) => self.nickname == *nickname,
            AnnotationEdit::Note(note) => self.note == *note,
        }
    }

    pub fn apply(&mut self, edit: &AnnotationEdit) {
        match edit {
            AnnotationEdit::Nickname(nickname) => self.nickname.clone_from(nickname),
            AnnotationEdit::Note(note) => self.note.clone_from(note),
        }
    }
}

/// Who an account is, for the row a first annotation creates. A row that
/// already exists keeps its own identity, since an annotation write restates
/// only its own column.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerIdentity {
    pub name: String,
    /// The bare tag, empty for a player outside any clan.
    pub clan: String,
}

/// One change to an account's annotation. `None` clears the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnotationEdit {
    Nickname(Option<String>),
    Note(Option<String>),
}

impl AnnotationEdit {
    /// The edit the text typed into a nickname field asks for. Blank text
    /// clears the nickname.
    pub fn nickname(text: &str) -> Self {
        Self::Nickname(trimmed_text(text))
    }

    /// The edit the text typed into a note field asks for. Blank text clears
    /// the note.
    pub fn note(text: &str) -> Self {
        Self::Note(trimmed_text(text))
    }

    /// Whether this clears its field.
    pub fn is_clear(&self) -> bool {
        match self {
            Self::Nickname(value) | Self::Note(value) => value.is_none(),
        }
    }
}

/// The name a player is shown under: the reader's nickname for them where one
/// is shown, else the name `names` gives the real one.
pub fn shown_name<'a>(names: NameDisplay, real: &'a str, annotation: Option<&'a PlayerAnnotation>) -> Cow<'a, str> {
    match annotation.and_then(|annotation| annotation.shown_nickname(names)) {
        Some(nickname) => Cow::Borrowed(nickname),
        None => names.player_name(real),
    }
}

/// Every annotated account the database holds.
pub async fn load(pool: &SqlitePool) -> Result<HashMap<AccountId, PlayerAnnotation>, sqlx::Error> {
    let rows = tracker::load_annotated_players(pool).await?;

    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let account = row.account_id;
            PlayerAnnotation::from_row(row).map(|annotation| (account, annotation))
        })
        .collect())
}

/// Writes `edit` to `account`'s row, creating the row from `identity` when the
/// tracker has none.
pub async fn save(
    pool: &SqlitePool,
    account: AccountId,
    identity: &PlayerIdentity,
    edit: &AnnotationEdit,
) -> Result<(), sqlx::Error> {
    let mut player =
        TrackedPlayer { last_name: identity.name.clone(), clan: identity.clan.clone(), ..TrackedPlayer::new(account) };
    let mut pending = Pending::default();
    match edit {
        AnnotationEdit::Nickname(nickname) => {
            player.nickname.clone_from(nickname);
            pending.nickname_changed(account);
        }
        AnnotationEdit::Note(note) => {
            // The column holds an empty string for an account without a note.
            player.notes = note.clone().unwrap_or_default();
            pending.note_changed(account);
        }
    }

    store::save(pool, &pending, &HashMap::from([(account, player)])).await
}

/// `text` trimmed, or `None` when nothing is left.
fn trimmed_text(text: &str) -> Option<String> {
    let text = text.trim();

    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> PlayerIdentity {
        PlayerIdentity { name: "Harvey635".to_owned(), clan: "RAIN".to_owned() }
    }

    /// A nickname set on an account the tracker has never met creates its row,
    /// reads back, and is gone again once cleared, leaving the note alone.
    #[tokio::test]
    async fn a_nickname_is_set_cleared_and_read_back() {
        let pool = wows_toolkit_config::test_pool().await;
        let account = AccountId(7);

        save(&pool, account, &identity(), &AnnotationEdit::nickname("  Camper ")).await.expect("the nickname lands");
        save(&pool, account, &identity(), &AnnotationEdit::note("holds the cap")).await.expect("the note lands");

        let read = load(&pool).await.expect("the annotations read back");
        assert_eq!(
            read.get(&account),
            Some(&PlayerAnnotation { nickname: Some("Camper".to_owned()), note: Some("holds the cap".to_owned()) })
        );
        let stored = store::load(&pool).await.expect("the tracker reads back");
        assert_eq!(stored[&account].last_name, "Harvey635", "the first write named the row it created");
        assert_eq!(stored[&account].nickname.as_deref(), Some("Camper"), "the tracker reads the same nickname");

        save(&pool, account, &identity(), &AnnotationEdit::nickname("")).await.expect("the clear lands");

        let read = load(&pool).await.expect("the annotations read back");
        assert_eq!(
            read.get(&account),
            Some(&PlayerAnnotation { nickname: None, note: Some("holds the cap".to_owned()) })
        );

        save(&pool, account, &identity(), &AnnotationEdit::note(" ")).await.expect("the note clear lands");

        let read = load(&pool).await.expect("the annotations read back");
        assert!(read.is_empty(), "an account with neither is not annotated");
        assert!(store::load(&pool).await.expect("the tracker reads back").contains_key(&account), "its row stays");
    }

    /// An annotation write keeps the identity a battle recorded, since a stale
    /// name from the replay inspector must not undo a rename.
    #[tokio::test]
    async fn an_annotation_leaves_a_recorded_identity_alone() {
        let pool = wows_toolkit_config::test_pool().await;
        let account = AccountId(7);
        let recorded =
            TrackedPlayer { last_name: "Renamed".to_owned(), clan: "NEW".to_owned(), ..TrackedPlayer::new(account) };
        let mut pending = Pending::default();
        pending.identity_changed(account);
        store::save(&pool, &pending, &HashMap::from([(account, recorded)])).await.expect("the identity lands");

        save(&pool, account, &identity(), &AnnotationEdit::nickname("Camper")).await.expect("the nickname lands");

        let stored = store::load(&pool).await.expect("the tracker reads back");
        assert_eq!(stored[&account].last_name, "Renamed");
        assert_eq!(stored[&account].clan, "NEW");
    }
}
