//! Ship details and pictures: `GET /api/v1/ships/{index}` and its `/image` and `/silhouette`.

use bytes::Bytes;
use serde::Deserialize;
use serde::Serialize;
use wows_core::game_types::GameParamId;

use crate::current_match::Build;
use crate::error::ApiError;
use crate::error::ErrorCode;

/// A ship's GameParams index, such as `PJSB018`: what the API names a ship by. Unlike the numeric
/// GameParams id, it reads the same in the game files, the replay and every build.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShipIndex(String);

impl ShipIndex {
    /// An index the game data gave.
    pub fn new(index: impl Into<String>) -> Self {
        Self(index.into())
    }

    /// Reads a request's path segment. A numeric GameParams id is refused with a pointer to the
    /// index rather than looked up, so a ship has one name in every URL.
    pub fn parse(segment: &str) -> Result<Self, ApiError> {
        let well_formed = !segment.is_empty()
            && segment.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            && !segment.bytes().all(|byte| byte.is_ascii_digit());
        if !well_formed {
            return Err(ApiError::new(
                ErrorCode::BadRequest,
                format!("{segment:?} is not a ship index; ships are named by GameParams index, such as PJSB018"),
            ));
        }

        Ok(Self(segment.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ShipIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipImageKind {
    /// The picture the port shows in the carousel and the tech tree.
    Preview(PreviewSize),
    /// The side profile drawn in battle.
    Silhouette,
}

/// Which of the port's pictures of a ship `/image` serves, chosen by its `size` parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewSize {
    /// 214x126, which every ship has.
    Small,
    /// 435x256, which a few ships lack.
    Large,
}

/// A PNG read from the game files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Png(pub Bytes);

/// One ship as the build's GameParams and translations describe it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ship {
    pub id: GameParamId,
    /// The GameParams index, such as `PJSB018`, which names the ship in this API's paths.
    pub index: ShipIndex,
    /// The GameParams name, such as `PJSB018_Yamato_1944`.
    pub param_name: String,
    /// The build the details are read from.
    pub build: Build,
    /// The language of the translated text. `None` when the build has no translations loaded.
    pub language: Option<String>,

    /// The short name the game shows. `None` when the build's translations do not name it.
    pub name: Option<String>,
    pub name_key: String,
    pub full_name: Option<String>,
    pub full_name_key: String,

    pub tier: u32,
    /// The ship class as GameParams names it, such as `Battleship`. `None` for a class this
    /// program does not know.
    pub class: Option<String>,
    pub class_name: Option<String>,
    pub class_name_key: Option<String>,
    /// The nation as GameParams names it, such as `Japan` or `United_Kingdom`.
    pub nation: String,
    /// The GameParams group, such as `upgradeable` (tech tree), `premium`, `special` or
    /// `ultimate`.
    pub group: String,
    pub is_test_ship: bool,
    /// The cosmetic series of a replica, such as `azurlane`.
    pub series: Option<String>,
    /// The GameParams index of the ship this one is a replica of.
    pub replica_of: Option<ShipIndex>,

    pub images: ShipImages,
}

/// Paths of the ship's pictures on this server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShipImages {
    pub preview: String,
    pub preview_large: String,
    pub silhouette: String,
}

impl ShipImages {
    pub fn for_ship(index: &ShipIndex) -> Self {
        Self {
            preview: format!("/api/v1/ships/{index}/image"),
            preview_large: format!("/api/v1/ships/{index}/image?size=large"),
            silhouette: format!("/api/v1/ships/{index}/silhouette"),
        }
    }

    /// The pictures of a ship whose index may not be known yet.
    pub fn of(index: Option<&ShipIndex>) -> Option<Self> {
        index.map(Self::for_ship)
    }
}
