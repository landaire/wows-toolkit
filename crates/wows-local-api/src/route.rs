//! Which endpoint a request names.

use hyper::Method;
use serde::Deserialize;
use wows_core::game_types::ArenaId;

use crate::current_match::Build;
use crate::error::ApiError;
use crate::error::ErrorCode;
use crate::replay::ReplayQuery;
use crate::ship::PreviewSize;
use crate::ship::ShipImageKind;
use crate::ship::ShipIndex;

/// Every path starts with this.
pub const PREFIX: &str = "/api/v1";

/// One endpoint, with what its path and query string hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    CurrentMatch,
    LastMatch,
    WebSocket,
    Ship {
        ship: ShipIndex,
    },
    ShipImage {
        ship: ShipIndex,
        kind: ShipImageKind,
    },
    Translate(TranslateQuery),
    /// The keys are in the request body.
    TranslateBatch,
    Languages {
        build: Option<Build>,
    },
    Replays(ReplayQuery),
    Replay {
        arena_id: ArenaId,
    },
    ReplayResults {
        arena_id: ArenaId,
    },
}

/// The single-key form of `/translate`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranslateQuery {
    pub key: String,
    #[serde(rename = "lang")]
    pub language: String,
    #[serde(default)]
    pub build: Option<Build>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildQuery {
    #[serde(default)]
    build: Option<Build>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageQuery {
    #[serde(default)]
    size: Option<PreviewSize>,
}

/// Which endpoint `method` and `path` name, with `query` read for it.
pub fn route(method: &Method, path: &str, query: Option<&str>) -> Result<Route, ApiError> {
    let not_found = || ApiError::new(ErrorCode::NotFound, format!("no endpoint at {path}"));
    let Some(rest) = path.strip_prefix(PREFIX) else {
        return Err(not_found());
    };
    let segments: Vec<&str> = rest.strip_prefix('/').ok_or_else(not_found)?.split('/').collect();
    let query = query.unwrap_or("");

    let refused = || ApiError::new(ErrorCode::MethodNotAllowed, format!("{path} does not take {method}"));
    let get_only = || if *method == Method::GET { Ok(()) } else { Err(refused()) };

    match segments.as_slice() {
        ["current-match"] => get_only().map(|()| Route::CurrentMatch),
        ["last-match"] => get_only().map(|()| Route::LastMatch),
        ["ws"] => get_only().map(|()| Route::WebSocket),
        ["ships", ship] if !ship.is_empty() => {
            get_only()?;
            Ok(Route::Ship { ship: ShipIndex::parse(ship)? })
        }
        ["ships", ship, "image"] if !ship.is_empty() => {
            get_only()?;
            let ImageQuery { size } = parse_query(query)?;
            // The small picture is the one every ship has.
            let size = size.unwrap_or(PreviewSize::Small);
            Ok(Route::ShipImage { ship: ShipIndex::parse(ship)?, kind: ShipImageKind::Preview(size) })
        }
        ["ships", ship, "silhouette"] if !ship.is_empty() => {
            get_only()?;
            Ok(Route::ShipImage { ship: ShipIndex::parse(ship)?, kind: ShipImageKind::Silhouette })
        }
        ["translate"] if *method == Method::POST => Ok(Route::TranslateBatch),
        ["translate"] => {
            get_only()?;
            Ok(Route::Translate(parse_query(query)?))
        }
        ["languages"] => {
            get_only()?;
            let BuildQuery { build } = parse_query(query)?;
            Ok(Route::Languages { build })
        }
        ["replays"] => {
            get_only()?;
            Ok(Route::Replays(parse_query(query)?))
        }
        ["replays", arena_id] => {
            get_only()?;
            Ok(Route::Replay { arena_id: parse_arena(arena_id)? })
        }
        ["replays", arena_id, "results"] => {
            get_only()?;
            Ok(Route::ReplayResults { arena_id: parse_arena(arena_id)? })
        }
        _ => Err(not_found()),
    }
}

fn parse_query<T>(query: &str) -> Result<T, ApiError>
where
    T: for<'de> Deserialize<'de>,
{
    serde_urlencoded::from_str(query)
        .map_err(|error| ApiError::new(ErrorCode::BadRequest, format!("invalid query string: {error}")))
}

fn parse_arena(segment: &str) -> Result<ArenaId, ApiError> {
    segment
        .parse::<i64>()
        .map(ArenaId::new)
        .map_err(|_| ApiError::new(ErrorCode::BadRequest, format!("{segment:?} is not an arena id")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replay::ReplaySort;
    use crate::replay::SortOrder;

    fn get(path: &str, query: Option<&str>) -> Result<Route, ApiError> {
        route(&Method::GET, path, query)
    }

    fn code(result: Result<Route, ApiError>) -> ErrorCode {
        result.expect_err("the request is refused").code
    }

    /// A ship is named by its index alone; a numeric GameParams id is refused rather than looked
    /// up, so every URL names a ship the same way.
    #[test]
    fn ships_are_named_by_index() {
        assert_eq!(
            get("/api/v1/ships/PJSB018/silhouette", None).unwrap(),
            Route::ShipImage { ship: ShipIndex::new("PJSB018"), kind: ShipImageKind::Silhouette }
        );
        assert_eq!(code(get("/api/v1/ships/4179605456", None)), ErrorCode::BadRequest);
        assert_eq!(code(get("/api/v1/ships/PJSB018..", None)), ErrorCode::BadRequest);
    }

    #[test]
    fn a_preview_is_small_unless_asked_large() {
        let preview = |query| match get("/api/v1/ships/PJSB018/image", query) {
            Ok(Route::ShipImage { kind: ShipImageKind::Preview(size), .. }) => Some(size),
            _ => None,
        };

        assert_eq!(preview(None), Some(PreviewSize::Small));
        assert_eq!(preview(Some("size=large")), Some(PreviewSize::Large));
        assert_eq!(code(get("/api/v1/ships/PJSB018/image", Some("size=huge"))), ErrorCode::BadRequest);
    }

    #[test]
    fn query_strings_are_decoded() {
        let route = get("/api/v1/translate", Some("key=IDS_PJSB018&lang=pt_br&build=13699633")).unwrap();
        assert_eq!(
            route,
            Route::Translate(TranslateQuery {
                key: "IDS_PJSB018".to_owned(),
                language: "pt_br".to_owned(),
                build: Some(Build::new(13_699_633)),
            })
        );

        let route =
            get("/api/v1/replays", Some("q=map%3AOcean%20and%20outcome%3Awin&sort=damage&order=ascending&limit=5"))
                .unwrap();
        assert_eq!(
            route,
            Route::Replays(ReplayQuery {
                query: Some("map:Ocean and outcome:win".to_owned()),
                sort: Some(ReplaySort::Damage),
                order: Some(SortOrder::Ascending),
                offset: None,
                limit: Some(5),
            })
        );
    }

    #[test]
    fn malformed_requests_are_refused_with_their_reason() {
        assert_eq!(code(get("/api/v1/translate", Some("lang=en"))), ErrorCode::BadRequest);
        assert_eq!(code(get("/api/v1/replays", Some("colour=red"))), ErrorCode::BadRequest);
        assert_eq!(code(get("/api/v1/replays/abc", None)), ErrorCode::BadRequest);
        assert_eq!(code(get("/api/v1/ships/", None)), ErrorCode::NotFound);
        assert_eq!(code(get("/api/v2/current-match", None)), ErrorCode::NotFound);
        assert_eq!(code(get("/api/v1", None)), ErrorCode::NotFound);
        assert_eq!(code(route(&Method::POST, "/api/v1/current-match", None)), ErrorCode::MethodNotAllowed);
        assert_eq!(code(route(&Method::DELETE, "/api/v1/translate", None)), ErrorCode::MethodNotAllowed);
    }

    #[test]
    fn the_batch_form_of_translate_is_a_post() {
        assert_eq!(route(&Method::POST, "/api/v1/translate", None).unwrap(), Route::TranslateBatch);
    }
}
