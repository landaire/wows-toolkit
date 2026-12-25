# Local API

**tl;dr:** turn on **Settings > Local API > Enable local API**. WoWs Toolkit then serves JSON on
`http://127.0.0.1:27810/api/v1/`. `GET /api/v1/current-match` gives the battle you are in,
`GET /api/v1/last-match` the latest one even after it ended, and `ws://127.0.0.1:27810/api/v1/ws`
pushes the battle to you every time it changes. Only programs on your own computer can connect.
The Current Match view does not need to be open.

The API serves what the Current Match view shows (the roster with translated ship names, clans,
divisions and statistics), ship details and pictures from the game files, game translations in
any language your game install has, and the replays WoWs Toolkit has indexed.

## Usage

1. Open **Settings**, find the **Local API** section, and turn on **Enable local API**. A message
   says where it is running. The server starts with WoWs Toolkit from then on.
2. The port is 27810 unless you change it in the same section. If another program uses it, the
   message says so; choose another port.
3. Make requests from your program, script or browser page.

```sh
curl http://127.0.0.1:27810/api/v1/current-match
curl http://127.0.0.1:27810/api/v1/last-match
curl http://127.0.0.1:27810/api/v1/ships/PJSB018
curl -o yamato.png http://127.0.0.1:27810/api/v1/ships/PJSB018/image
curl "http://127.0.0.1:27810/api/v1/translate?key=IDS_PJSB018&lang=de"
curl "http://127.0.0.1:27810/api/v1/replays?q=outcome:win&limit=5"
```

A web page following the current match:

```js
const socket = new WebSocket("ws://127.0.0.1:27810/api/v1/ws");

socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  switch (message.type) {
    case "match_started":
      console.log("battle started", message.match_id);
      break;
    case "match_ended":
      console.log("battle ended", message.match_id);
      break;
    case "snapshot":
      if (message.match === null) {
        console.log("no battle in progress");
        break;
      }
      for (const player of message.match.enemy.players) {
        console.log(player.name, player.ship.name, player.stats?.win_rate);
      }
      break;
  }
});
```

## Conventions

- Every path starts with `/api/v1`. Fields may be added within `v1`; existing fields keep their
  meaning and type.
- Text WoWs Toolkit translated comes with the game translation key it was translated from, in a
  field of the same name ending in `_key`, such as `"name": "Yamato", "name_key": "IDS_PJSB018"`.
  Pass any key to `/api/v1/translate` to read it in another language. A translated field is
  `null` when the game data has no text for the key.
- Raw identifiers are included beside names: GameParams ids (`id`, numbers) and indexes
  (`index`, such as `PJSB018`), account ids, entity ids, team ids, clan ids, arena ids and build
  numbers.
- A ship is named in paths by its GameParams index only, such as `/api/v1/ships/PJSB018`. A
  numeric GameParams id in a path is refused with `bad_request`. Every ship object carries
  `images` with the paths of its pictures, `null` until its index is known.
- Absent values are `null`, never `0` or `""`.
- Times are RFC 3339 in UTC, such as `2026-05-28T20:26:40Z`.

### Identifying yourself

"Self" is the player running the game in `/api/v1/current-match` and the WebSocket snapshots,
and the player who recorded the replay in `/api/v1/replays`. It is marked the same way
everywhere:

- a top-level `self_player` object with `name`, `account_id`, `entity_id`, `team_id` and `ship`
  (`id` and `index`). Fields are `null` until they are known: in a battle, `account_id`,
  `entity_id` and `team_id` arrive once the game writes the roster to the replay file; the
  replay index keeps no entity or team ids.
- `relation: "self"` and `is_self: true` on that player's entry in the player lists. Every other
  player has `is_self: false` and `relation` `ally` or `enemy`.

### Errors

Every failed request answers with an HTTP error status and this body:

```json
{ "error": { "code": "no_match", "message": "no match has been observed since the program started" } }
```

Branch on `code`; `message` is for people and may change.

| `code` | Status | Meaning |
| --- | --- | --- |
| `not_found` | 404 | No endpoint has this path. |
| `method_not_allowed` | 405 | The endpoint does not take this method. |
| `bad_request` | 400 | A query parameter, path segment or body is malformed. |
| `forbidden_host` | 403 | The `Host` header names another machine. |
| `forbidden_origin` | 403 | The request comes from a web page served by another machine. |
| `payload_too_large` | 413 | The request body is too large. |
| `request_timeout` | 408 | The request body did not arrive within 10 seconds. |
| `no_match_in_progress` | 404 | No battle is in progress (`/current-match`). |
| `no_match` | 404 | No match has been observed since WoWs Toolkit started (`/last-match`). |
| `no_game_data` | 503 | No game data is loaded, or none for the build asked for. |
| `unknown_ship` | 404 | The game data has no ship with this id or index. |
| `image_not_found` | 404 | The game files have no such picture of the ship. |
| `unknown_language` | 404 | The build has no translations in this language. |
| `index_unavailable` | 503 | The replay index is not open yet. |
| `unknown_replay` | 404 | The replay index has no replay with this arena id. |
| `replay_unreadable` | 422 | The replay file could not be read or parsed. |
| `too_many_connections` | 503 | Every WebSocket slot is taken. |
| `internal` | 500 | WoWs Toolkit failed in a way the request could not have prevented. |

### Browser pages

Requests without an `Origin` header (curl, scripts, other programs) are always answered. Browser
pages may use the API only when they are served from this computer (`http://localhost:...`,
`http://127.0.0.1:...`, `http://[::1]:...`); pages from any other site are refused, so a web site
you visit cannot read your data through your browser. Pages opened as local files (`file://`)
are refused too: browsers send them with the origin `null`, which sandboxed frames on any web
site also send. Serve such a page from a local web server instead, for example
`python -m http.server 8000` in its folder, then open `http://localhost:8000/`.

### Security

The API has no authentication, so it is limited to programs on this computer, as the MCP server
is. Both servers use the same allowlists, defined once in `wows-local-api`'s `loopback` module.

| Check | Local API | MCP server |
| --- | --- | --- |
| Listens on | 127.0.0.1 only; any other address is refused at bind | the configured loopback address; others are refused |
| `Host` header | `localhost`, `127.0.0.1`, `[::1]` or the bound address, else `forbidden_host` | same list |
| `Origin` header | absent, or `http(s)://localhost`, `127.0.0.1`, `[::1]` on any port, else `forbidden_origin`; `null` refused | same list |
| WebSocket upgrade | same `Host` and `Origin` checks as every other request | not offered |
| CORS | the request's origin is echoed only after it passed the check | not offered |
| Files read | replays only at paths the replay index holds, regular files only, at most 256 MB; pictures only from the loaded build's game files | replays inside the replay folders, game files inside a build |
| Paths from clients | none accepted | confined to the folders above |

## Endpoints

### `GET /api/v1/current-match`

The battle you are in, with `in_progress` true. `no_match_in_progress` whenever no battle is in
progress: before the first one and after each one ends. Use `/api/v1/last-match` for a battle
that has ended.

Fields fill in as the battle goes on: the roster names and ships are known at once; account ids,
clans, entity and team ids once the game writes the roster to the replay file (`arena_id` is
set then); statistics once the lookup returns. While the API is on, the lookup is made for every
battle whether or not the Current Match view is open. `stats.state` says where it is: `idle`,
`scanning`, `fetching`, `ready` or `failed` (with `reason`, for example when the statistics
service's request budget is spent). `held` appears only for a moment as the API starts, before
the lookup it asks for is sent.

```json
{
  "match_id": 1780000000,
  "self_player": {
    "name": "Recorder",
    "account_id": 500100,
    "entity_id": 640215,
    "team_id": 0,
    "ship": {
      "id": 4179605456,
      "index": "PJSB018",
      "images": {
        "preview": "/api/v1/ships/PJSB018/image",
        "preview_large": "/api/v1/ships/PJSB018/image?size=large",
        "silhouette": "/api/v1/ships/PJSB018/silhouette"
      }
    }
  },
  "started_at": "2026-05-28T20:26:40Z",
  "in_progress": true,
  "arena_id": 3315901204224771,
  "build": 13699633,
  "language": "en",
  "map_id": "spaces/16_OC_bees_to_honey",
  "map": "Shards",
  "map_key": "IDS_SPACES/16_OC_BEES_TO_HONEY",
  "scenario_id": "Domination",
  "scenario": "Domination",
  "scenario_key": "IDS_SCENARIO_DOMINATION",
  "battle_type": "RandomBattle",
  "match_group": "pvp",
  "rated": true,
  "game_data_loaded": true,
  "stats": { "state": "ready" },
  "friendly": {
    "average_win_rate": 54.5,
    "average_personal_rating": 1650.0,
    "players": [
      {
        "name": "Recorder",
        "relation": "self",
        "is_self": true,
        "ship": {
          "id": 4179605456,
          "index": "PJSB018",
          "images": {
            "preview": "/api/v1/ships/PJSB018/image",
            "preview_large": "/api/v1/ships/PJSB018/image?size=large",
            "silhouette": "/api/v1/ships/PJSB018/silhouette"
          },
          "name": "Yamato",
          "name_key": "IDS_PJSB018",
          "tier": 10,
          "class": "Battleship",
          "class_name": "Battleship",
          "class_name_key": "IDS_Battleship",
          "nation": "Japan"
        },
        "account_id": 500100,
        "entity_id": 640215,
        "team_id": 0,
        "division_id": null,
        "realm": "EU",
        "clan": { "id": 500200300, "tag": "TAG", "color": 13428223 },
        "is_bot": false,
        "met_before": 500100,
        "twitch_candidates": [{ "login": "recorder_tv", "minutes": [-3, 1] }],
        "twitch_history": null,
        "stats": {
          "status": "ok",
          "battles": 4210,
          "win_rate": 54.5,
          "average_damage": 71000,
          "personal_rating": 1650.0,
          "ship_battles": 312,
          "ship_win_rate": 57.1,
          "ship_average_damage": 98500,
          "ship_personal_rating": 1820.0
        }
      }
    ]
  },
  "enemy": { "average_win_rate": null, "average_personal_rating": null, "players": [] }
}
```

- `match_id`: identifies the match; the Unix second its battle started.
- `relation`: `self`, `ally` or `enemy`; `is_self` is true for `self`. See
  [Identifying yourself](#identifying-yourself).
- `language`: the language of every translated field; WoWs Toolkit's game text language.
- `rated`: whether personal rating applies to the battle type. Ratings are `null` where it does
  not.
- `game_data_loaded`: whether ships are resolved against the battle's game data. Until then only
  `ship.id` is set.
- `clan.color`: `0xRRGGBB` as a number.
- `met_before`: the account the replay index has seen under this name before, or `null`.
- `twitch_candidates`: Twitch chat logins resembling the player's name that chatted around the
  battle, with the minutes relative to its start.
- `twitch_history`: the earlier battles in which a login matched the player, not counting this
  one, as `{ "logins": [...], "battles": 2, "last_seen": "2026-05-20T18:40:00Z" }`. `null` for a
  player never matched, for bots, for yourself, and until the player's account is known.
- `stats.status`: `ok`, `hidden` or `unavailable`, as the statistics service reports it.

### `GET /api/v1/last-match`

The latest battle observed since WoWs Toolkit started, in the same form as
`/api/v1/current-match`, with `in_progress` true while it lasts and false after it ended. It
stays until the next battle starts. `no_match` until a battle has been observed.

### `GET /api/v1/ws`

A WebSocket. Every message is a JSON text message with a `type`:

- `{"type": "snapshot", "match": {...}}`: the battle in progress as `/api/v1/current-match`
  gives it, or `"match": null` while no battle is in progress. Sent on connect and after every
  change.
- `{"type": "match_started", "match_id": 1780000000}`: a battle began. Its snapshot follows.
- `{"type": "match_ended", "match_id": 1780000000}`: the battle ended or was left. A snapshot
  with `"match": null` follows. Read the finished battle from `/api/v1/last-match`.

A battle that started and ended between two updates is still announced: `match_started` and
`match_ended` arrive together, so every start is followed by an end; read it from
`/api/v1/last-match`.

Messages you send are ignored. The server answers pings, and closes the socket with code 1001
when WoWs Toolkit stops the API.

### `GET /api/v1/ships/{index}`

One ship from the loaded game data, named by its GameParams index, such as `PJSB018`. Take the
index from the `index` field of any ship object, or follow its `images` paths directly.

```json
{
  "id": 4179605456,
  "index": "PJSB018",
  "param_name": "PJSB018_Yamato_1944",
  "build": 13699633,
  "language": "en",
  "name": "Yamato",
  "name_key": "IDS_PJSB018",
  "full_name": "Yamato",
  "full_name_key": "IDS_PJSB018_FULL",
  "tier": 10,
  "class": "Battleship",
  "class_name": "Battleship",
  "class_name_key": "IDS_Battleship",
  "nation": "Japan",
  "group": "upgradeable",
  "is_test_ship": false,
  "series": null,
  "replica_of": null,
  "images": {
    "preview": "/api/v1/ships/PJSB018/image",
    "preview_large": "/api/v1/ships/PJSB018/image?size=large",
    "silhouette": "/api/v1/ships/PJSB018/silhouette"
  }
}
```

- `class`: `Destroyer`, `Cruiser`, `Battleship`, `AirCarrier` or `Submarine`, as GameParams names
  it.
- `nation`: as GameParams names it, such as `USA`, `United_Kingdom` or `Pan_Asia`.
- `group`: GameParams group, such as `upgradeable` (tech tree), `premium`, `special`, `ultimate`
  or `superShip`.
- `series`: the cosmetic series of a replica, such as `azurlane`.
- `replica_of`: the index of the ship this one is a replica of.

### `GET /api/v1/ships/{index}/image` and `GET /api/v1/ships/{index}/silhouette`

PNG pictures from the game files: the picture the port shows, and the side profile drawn in
battle. `image_not_found` when the build has none.

`/image` takes `size=small` (the default, 214x126) or `size=large` (435x256), such as
`/api/v1/ships/PJSB018/image?size=large`. A few ships have no large picture. Ships' `images`
objects list both as `preview` and `preview_large`. Pictures are read from the game install;
game data cached for an older build has silhouettes but no port pictures.

### `GET /api/v1/translate?key={key}&lang={language}`

One game translation key in one language. Add `&build={build}` to read another build's
translations than the loaded one.

```json
{ "language": "de", "build": 13699633, "key": "IDS_PJSB018", "text": "Yamato" }
```

`text` is `null` when the language has no entry for the key.

### `POST /api/v1/translate`

Many keys at once, up to 2000. Send `Content-Type: application/json`:

```json
{ "language": "de", "keys": ["IDS_PJSB018", "IDS_Battleship"], "build": null }
```

```json
{
  "language": "de",
  "build": 13699633,
  "translations": [
    { "key": "IDS_PJSB018", "text": "Yamato" },
    { "key": "IDS_Battleship", "text": "Schlachtschiff" }
  ]
}
```

The translations are in the order the keys were sent.

### `GET /api/v1/languages`

The languages the loaded build, or `?build={build}`, has translations in, and the one WoWs
Toolkit's own translated fields use.

```json
{ "build": 13699633, "current": "en", "available": ["cs", "de", "en", "es", "fr", "ja", "pt_br", "zh_tw"] }
```

### `GET /api/v1/replays`

The replays WoWs Toolkit has indexed, newest first, a page at a time. Parameters, all optional:

| Parameter | Meaning |
| --- | --- |
| `q` | A query in the Search tab's syntax, such as `map:Ocean and outcome:win`, `self.damage>=100000` or `count(relation:enemy and class:dd)>=3`. Every replay when absent. |
| `sort` | `date`, `map`, `mode`, `outcome`, `damage`, `kills`, `pr` or `mc`. Default `date`. |
| `order` | `descending` (default) or `ascending`. |
| `limit` | Replays per page, 1 to 100. Default 25. |
| `offset` | Replays to skip. Pass the previous page's `next_offset`. At most 10000. |

```json
{
  "replays": [
    {
      "arena_id": 3315901204224771,
      "played_at": "2026-05-28T20:26:40Z",
      "build": 13699633,
      "map": "Shards",
      "map_id": "spaces/16_OC_bees_to_honey",
      "map_key": "IDS_SPACES/16_OC_BEES_TO_HONEY",
      "game_mode": "Domination",
      "game_mode_id": 7,
      "scenario_id": "Domination",
      "game_mode_key": "IDS_SCENARIO_DOMINATION",
      "battle_type": "RandomBattle",
      "match_group": "pvp",
      "outcome": "win",
      "player_account_id": 500100,
      "self_player": {
        "name": "Recorder",
        "account_id": 500100,
        "entity_id": null,
        "team_id": null,
        "ship": {
          "id": 4179605456,
          "index": "PJSB018",
          "images": { "preview": "/api/v1/ships/PJSB018/image", "preview_large": "/api/v1/ships/PJSB018/image?size=large", "silhouette": "/api/v1/ships/PJSB018/silhouette" }
        }
      },
      "ship": {
        "id": 4179605456,
        "index": "PJSB018",
        "images": { "preview": "/api/v1/ships/PJSB018/image", "preview_large": "/api/v1/ships/PJSB018/image?size=large", "silhouette": "/api/v1/ships/PJSB018/silhouette" },
        "name": "Yamato",
        "name_key": "IDS_PJSB018"
      },
      "survived": true,
      "damage": 132000,
      "kills": 2,
      "personal_rating": 2210.5,
      "match_contribution": 1.4,
      "economics": {
        "base_credits": 80000,
        "gross_credits": 152400,
        "battle_cost": 171000,
        "net_credits": -18600,
        "ship_xp": 2420,
        "free_xp": 121
      },
      "results_available": true,
      "replay_path": "C:\\Games\\World_of_Warships\\replays\\20260528_222640_PJSB018-Yamato_16_OC_bees_to_honey.wowsreplay"
    }
  ],
  "next_offset": 1
}
```

`map`, `game_mode` and `ship.name` are the text the index stored, in the language WoWs Toolkit
was in when the replay was indexed. The `_key` fields come from the replay file and are `null`
when the file can no longer be read. `outcome` is `win`, `loss`, `draw` or `unknown`.
`economics` is the recording player's credits and experience: `gross_credits` is what the
battle earned, `battle_cost` the service, resupply and other costs paid in credits, and
`net_credits` the difference, negative when the battle cost more than it earned. The credit
fields are `null` for a battle that pays no credits, such as a training room, and `free_xp` for
one that pays no free experience. `economics` is `null` when the replay's results do not carry
them.
`next_offset` is `null` on the last page, and also once it would pass 10000, the deepest offset
allowed; narrow the query with `q` to reach older replays.

### `GET /api/v1/replays/{arena_id}`

One indexed replay: its listing entry, what the replay file's header says, and every player.

```json
{
  "arena_id": 3315901204224771,
  "...": "every field of a /api/v1/replays entry",
  "header": {
    "player_name": "Recorder",
    "client_version": "15,4,0,13699633",
    "date_time": "28.05.2026 22:26:40",
    "duration_limit": 1200,
    "players_per_team": 12
  },
  "players": [
    {
      "account_id": 500100,
      "name": "Recorder",
      "clan": "TAG",
      "realm": "EU",
      "relation": "self",
      "is_self": true,
      "division_id": null,
      "ship": {
        "id": 4179605456,
        "index": "PJSB018",
        "images": { "preview": "/api/v1/ships/PJSB018/image", "preview_large": "/api/v1/ships/PJSB018/image?size=large", "silhouette": "/api/v1/ships/PJSB018/silhouette" },
        "name": "Yamato",
        "name_key": "IDS_PJSB018",
        "class": "Battleship",
        "nation": "Japan",
        "tier": 10,
        "is_test_ship": false
      },
      "survived": true,
      "damage": 132000,
      "kills": 2,
      "spotting_damage": 15000,
      "potential_damage": 2400000,
      "damage_received": 61000,
      "planes_killed": 14,
      "anti_air_damage": 21500,
      "personal_rating": 2210.5,
      "match_contribution": 1.4,
      "disconnected": false
    }
  ]
}
```

`header` is `null` when the replay file can no longer be read. `relation` is `self` (the
player who recorded the replay), `ally` or `enemy`; `self_player` is read from the roster.
Results are `null` when the replay holds none. `planes_killed` counts the planes shot down by the
ship's anti-air and by the player's own aircraft; `anti_air_damage` is the ship's alone.

### `GET /api/v1/replays/{arena_id}/results`

The replay's complete results, in the document **Export > JSON** writes: `metadata`, every
player's ship, build, damage, ribbons and achievements in `vehicles`, `game_chat`, and the
recording player's credits and experience in `economics`. Enemy builds are left out, as in an
ordinary export. The replay is parsed with the game data of its
own build, which takes a few seconds.

```json
{
  "arena_id": 3315901204224771,
  "build": 13699633,
  "results_pending": false,
  "replay_path": "C:\\Games\\World_of_Warships\\replays\\20260528_222640_PJSB018-Yamato_16_OC_bees_to_honey.wowsreplay",
  "export": { "metadata": { "...": "..." }, "vehicles": [], "game_chat": [], "economics": { "...": "..." } },
  "keys": { "...": "see below" }
}
```

Text in `export` is in WoWs Toolkit's language. `keys` gives what it was translated from, with
one entry per `export.vehicles` entry, in the same order:

```json
{
  "map_id": "spaces/16_OC_bees_to_honey",
  "map_key": "IDS_SPACES/16_OC_BEES_TO_HONEY",
  "scenario_id": "Domination",
  "game_mode_key": "IDS_SCENARIO_DOMINATION",
  "vehicles": [
    {
      "account_id": 500100,
      "entity_id": 640215,
      "team_id": 0,
      "is_self": true,
      "ship_id": 4179605456,
      "ship_index": "PJSB018",
      "ship_images": { "preview": "/api/v1/ships/PJSB018/image", "preview_large": "/api/v1/ships/PJSB018/image?size=large", "silhouette": "/api/v1/ships/PJSB018/silhouette" },
      "ship_name_key": "IDS_PJSB018",
      "class": "Battleship",
      "class_key": "IDS_Battleship",
      "achievements": [
        { "id": "PCH011_InstantKill", "name_key": "IDS_ACHIEVEMENT_INSTANT_KILL", "description_key": "IDS_ACHIEVEMENT_DESCRIPTION_INSTANT_KILL" }
      ],
      "ribbons": [
        { "id": "RIBBON_MAIN_CALIBER", "name_key": "IDS_RIBBON_RIBBON_MAIN_CALIBER", "description_key": "IDS_RIBBON_DESCRIPTION_RIBBON_MAIN_CALIBER" }
      ]
    }
  ]
}
```

`achievements` and `ribbons` follow the order of the vehicle's own lists in `export`. The map and
mode keys are `null` when the replay file's header can no longer be read. Build entries in
`export` (upgrades, signals, modules, abilities) carry their `game_params_name` identifier. `results_pending` is true for a battle that has only just ended, whose server
results are not in the replay yet.

`export.economics` is left out when the replay's results do not carry the recording player's
credits and experience. Otherwise it holds `premium` (`None`, `Wargaming` or `Warships`),
`credits` and `experience`. `credits` is `null` for a battle that pays no credits; it lists
`base`, `battle`, `bonuses`, `compensation`, `penalty`, `gross`, the operating `costs`, their
total `battle_cost`, and `net`, which is `gross` less `battle_cost`. `experience` lists `base`,
`ship`, `free` and `commander`.
