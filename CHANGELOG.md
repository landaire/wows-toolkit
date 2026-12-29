# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Features

- *(toolkit)* Ship the new desktop app to everyone. It replaces the egui app and keeps the settings saved by earlier versions
- *(renderer)* Choose a CLI export's video length with `--video-length` (1 to 600 seconds) or play it at a speed with `--speed` (at least 1x), or with `video_length` or `speed` in the config. The length is fitted to the rendered stretch of the replay rather than the match time limit, and the default bitrate follows the video's length. `--max-size-mib` refuses a size the video cannot be made to fit
- *(renderer)* Count the battle clock down once per game second instead of jumping when the server's time update arrives
- *(toolkit)* Fit an exported video to a length or play it at a speed from the renderer's export settings, which say how fast or how long the open replay's video comes out. Saved with the other defaults, and batch renders use it too
- *(toolkit)* Count only Random and Ranked battles in a replay group header's win rate, colored by its account win rate band, with a listing option to count every game mode instead
- *(toolkit)* Color each team's average win rate and personal rating in the Player Tracker's Current Match by the band the value falls in, as a player's figures are colored
- *(toolkit)* Keep the Player Tracker's Current Match visible after returning to port. Use the match picker to revisit battles from this app session
- *(toolkit)* Label the Player Tracker's Current Match figures as Random battle statistics in every battle type other than Random battles, since those are the statistics it shows there
- *(toolkit)* Serve the current and last battle, ship details and pictures, game translations and indexed replays to programs on your computer over a local HTTP and WebSocket API, turned on in Settings > Local API. See [docs/local-api.md](docs/local-api.md)
- *(toolkit)* Open stats for every replay a search matches with the Stats button in the Search tab. They open in a tab of their own, apart from the session's, and Reload runs the search again
- *(toolkit)* Generate a stats card from the replays selected in the replay list
- *(toolkit)* Show the nicknames and notes given to players in the Replay Inspector
- *(toolkit)* List the replays of every game version in one replays folder, and hide replays of versions that have no game data installed or cached, with a listing option to show them
- *(toolkit)* Show the recording player's credits and experience in the Replay Inspector header: a Net Credits tile first in the row, whose hover breaks down base credits, premium, bonuses, compensation, penalty, each operating cost, battle cost, and ship, free and commander XP, computed as the game client computes its post-battle screen
- *(toolkit)* Search replays by `base-credits`, `gross-credits` (`credits`), `battle-cost` (`cost`), `net-credits` (`net`), `ship-xp` and `free-xp`, and show credits earned, battle cost and net credits on a replay's hover card. Indexed replays are read again once to fill them in
- *(toolkit)* Add the recording player's economics to the replay JSON export, the local API's replay summaries and results, and the MCP replay search
- *(toolkit)* Total the free XP, credits earned and net credits of the games in the Stats tab's Overview, and chart free XP and net credits
- *(toolkit)* Show the planes each player shot down and their anti-air damage in the Replay Inspector table, split by aircraft kind on hover, and in the expanded row also by the ship the aircraft came from. Planes a player's own aircraft shot down are told apart from those of the ship's anti-air
- *(toolkit)* Search replays by the planes a player shot down with `planes` (`planes-killed`) and by their ship's anti-air damage with `aa-damage` (`aa`), such as `self.planes>=20` or `any(relation:enemy and aa-damage>=50k)`. Indexed replays are read again once to fill them in
- *(toolkit)* Add planes shot down and anti-air damage to the replay JSON and CSV exports, split by aircraft kind and by what shot the planes down, and to the local API's and MCP server's players of a replay
- *(replayshark)* Add planes shot down and anti-air damage to each player's results, with their splits and per opponent
- *(toolkit)* List the ships a player destroyed, with the armament and time, on their Kills cell's hover and in the row's expanded Kills column, and name who destroyed a player, with what and when, on their name's hover
- *(toolkit)* Give a player a nickname or note by right-clicking their name in the Replay Inspector, its chat and header, the Player Tracker and Current Match, with a pencil beside the name when a note is set
- *(toolkit)* Keep Twitch chat matches per account, including those found during a live battle, and mark a player seen in Twitch chat in earlier battles but not this one with a clock-badged Twitch icon whose hover names the logins, the battles and when they were last seen
- *(wows-query)* Summarize `quantity_values` over every class when its group names no class, with each class's own statistics in `by_class`, so the slowest shells of a tier can be found across classes
- *(wows-query)* Name the ships that do not defeat the plate in `penetration_search` as `failing`, each with its strongest weapon of that ammo and its penetration
- *(wows-query)* Run jq filters over JSON values in the sandboxed worker with `jq_worker::evaluate_json`, alongside stored GameParams entries with `jq_worker::evaluate`
- *(wows-query)* Tell whether one main battery salvo can sink a ship with `salvo_kill`: trace the shell through the target's armor, place every shell where it deals the most given saturation, and give the shells that must hit at stock HP and with the target's best HP build. `ship_hit_locations` explains that a section keeps taking its own 16.5% once the hull pool is spent
- *(wows-query)* Explain submarine dive capacity as the seconds a full battery lasts underwater and its recharge rate as seconds regained per second on the surface, rank `battery.recharge_time` (time to refill from empty) in `stat_search`, and give the dive capacity, recharge rate and recharge time with builds in `ship_stats`
- *(toolkit)* Name the build link action in a player's menu Open Build in WoWs SB, after the site it opens
- *(toolkit)* Start replay hover previews at the battle start rather than the pre-battle countdown
- *(toolkit)* Color the Stats tab's Random and Ranked win rates, in the session record, the per-ship headers and the Ships panel, by the band the rate falls in, as the Player Tracker does
- *(toolkit)* Choose whether session stats hold a saved session or every battle since the app opened, from the replay listing's options or the Stats tab's filter bar. The saved session is kept while the other is shown, and an empty session says what fills it
- *(toolkit)* Choose which elements a replay listing row shows from the listing's options: personal rating, match contribution, division, damage, kills and battle time. A row whose stats line is hidden centres its name on the map. The choices are saved
- *(toolkit)* Show or hide any Replay Inspector column from Replay Settings or a column's right-click menu. Reset visibility to the default columns without changing their layout
- *(toolkit)* Mark a replay listing row with the Twitch logo when another player of the battle was seen in the monitored Twitch chat, and name each player and their Twitch login on the row's hover card. The listing's options can hide the mark
- *(toolkit)* Add battles played to the session stats as the game writes them to its replays folder, and show set, added and cleared session battles in the Stats tab at once
- *(toolkit)* Add a replay opened from the game's replays folder listing to the saved session stats
- *(toolkit)* Bring the Stats tab forward on its Overview after Set as Session Stats
- *(toolkit)* Mark players seen in Twitch chat during a battle with you in the Player Tracker's Players list with a Twitch glyph naming the login, and narrow the list to them with the Seen in Twitch chat box. The choice is saved
- *(toolkit)* Leave ships, single games and days out of the stats. The Stats tab's filter bar picks the ships counted and a span of days, a Matches panel lists every game with a box that keeps it or leaves it out, the Ships panel can leave a ship out, and Reset filters shows every game again. The session's choices are saved
- *(toolkit)* Drag a stats line chart's value or game axis to stretch or squeeze that axis alone, or scroll over it
- *(toolkit)* Chart potential damage, damage received, hits, fires, floods, citadels, critical hits, distance traveled, capture points, planes shot down, anti-air damage, time lived, survival rate, torpedoes spotted, heals and match contribution in the Stats tab, each picked from a list that narrows as its name is typed. Battles stored without these figures are left out of them rather than counted as zero. A win rate in a chart's tooltip is colored by its band
- *(toolkit)* List each plate a cast arc struck in the armor viewer's trajectory editor, with its thickness, strike angle, zone and material and what the shell did there, and say how the shell arrived. Click a salvo or shell in the incoming fire log to draw its path through the hull and list the plates it struck
- *(toolkit)* Offer the replay renderer's drawing tools and undo without a collab session
- *(toolkit)* Fill a circle, rectangle or triangle in the replay renderer by pressing its tool's button again
- *(toolkit)* Add Clear All to the replay renderer's drawing tools, taken back by one undo
- *(toolkit)* Edit a picked drawing in the replay renderer from a popup beside it: its size, ink and fill, a placed ship's side, and a button that erases it
- *(toolkit)* Mark a measurement in the replay renderer and its exports with a tick every half kilometre, the kilometres every two and its whole length
- *(toolkit)* Refuse the replay renderer's drawing tools with a lock while the collab host has locked annotations
- *(toolkit)* List a ship's splash boxes by group in the armor viewer's Layers tab, with a checkbox for each box and group, and outline the boxes of a hovered row on the hull
- *(toolkit)* Show how to Shift+click the hull to cast a shell in the armor viewport and the Trajectory section while no arc is cast, show a crosshair while Shift is held over the hull, and say why a Shift+click cast nothing
- *(toolkit)* Cut the starboard side of a ship away in the armor viewer with the Section slider in the Display tab, down to the centerline, to see and hover the plates inside. A shell cast at the ship still crosses the plates that are cut away
- *(toolkit)* Group the armor viewer options into Ship, Layers, Analysis and Display tabs on the panel's edge. The search covers every tab, counts the matches on each and shows the first tab holding one, and the chosen tab and open sections are remembered. Ctrl+Tab moves between the tabs
- *(armor)* Start the armor viewer with the water off and the grid showing. A saved choice to show the water is kept
- *(toolkit)* Choose a placed ship's hull, Concealment Expert and range mods, and its own range circles on the tactics board when it is picked alone
- *(toolkit)* Follow the collab host's layers, per-ship ranges and hidden trails in the renderer and the watched window, tell the session of layer and per-ship changes made here, and send web peers the recording player's silhouette and watchers the host's trails. A peer locked out of the settings keeps the host's layers, and a peer that joins late is sent what the host shows now
- *(toolkit)* Choose which layers a watched collab playback draws from its own display toggles
- *(toolkit)* Draw a placed ship's range circles in a watched collab playback and in the web client. The host sends the ranges it reads from the battle's game data, which a watcher does not have
- *(toolkit)* Draw trails in the replay renderer and exported videos from every recorded position, rather than from the frames the bake kept
- *(toolkit)* Offer the stats panel in the replay renderer, drawn with the recording player's ship silhouette, and film it in exports. A merged replay opens on the team rosters
- *(toolkit)* Open a Match Timeline window from the replay panel's Actions menu, with event filters, search, copy and save to file
- *(toolkit)* Warn once the game data loads when the install folder lists no replays
- *(toolkit)* Autoload and announce a battle that lands in the folder on screen as well as the install folder, and only count one landing in a folder that is not on screen
- *(toolkit)* Render a date or ship group to video or the clipboard, and set or add it as session stats, from its header's context menu
- *(toolkit)* Render a single replay to video or the clipboard from its row's context menu
- *(toolkit)* Contribute battles whose results never arrive once the grace window lapses, and replays recorded while the app was closed
- *(toolkit)* Apply the saved self range filter when a renderer opens, and save it with the defaults
- *(toolkit)* Film saved range circles in batch exports and show each replay's encode progress
- *(toolkit)* Export every video at 60 seconds and 30 frames per second, moving ships between the frames the bake kept
- *(toolkit)* Write trails, annotations and placed ranges into exported videos
- *(renderer)* Add speed trail, dead ship trail and score timer toggles
- *(renderer)* Name exported videos by battle start, player, map and ship so they sort chronologically
- *(toolkit)* Flag players seen in the monitored Twitch chat around a battle in the replay panel
- *(toolkit)* List disconnect times, reconnect times, and durations in columns on a replay player's connection tooltip
- *(renderer)* Draw the camera direction as a translucent wedge that tapers from the ship icon's center to a point one icon length out, beneath every ship icon
- *(toolkit)* Generate a build's game constants from the installed client when GitHub has none for it, with the status bar and a notice saying when it runs and how it went
- *(toolkit)* Add an "Anonymize player names" listing option that shows generated names and clan tags everywhere the app displays players and in exported videos. Result exports keep the real ones
- *(wows-query)* Add searchable computed quantities for ballistics, torpedoes, underwater weapons, and comparison factors
- *(wows-query)* Expand battle impact with fixed-range accuracy, ammo, overmatch, secondaries, maneuverability, consumables, funny buttons, and commander talents
- *(wows-query)* Calculate dispersion with a captain skill from another game-data build
- *(wows-query)* Include raw AP penetration and fuse-arming threshold in battle impact firepower
- *(wows-query)* Compare dispersion with and without one named build item at a fixed 12 km default
- *(wows-query)* Resolve PvO as Prins van Oranje
- *(wows-query)* Compare a ship's main battery gun modules as the attacker against a class and tier of targets
- *(insights)* Rate each player's match contribution (MC) on the PR scale and store it, with its formula version, in the replay index. It weighs damage and kills against expected values, the share of the team's damage, fire drawn against class peers and the team, spotting, objectives, anti-air, torpedo warnings and critical bursts that remove half an enemy's hit points within 10 s. Only Random and Ranked battles are rated
- *(toolkit)* Show MC beside PR in the replay table, search results and stats, and break either rating into its parts on hover, each part marked static (a fixed expectation) or dynamic (expected values or this battle's players)
- *(toolkit)* Show a ship's value when the pointer rests on a point or bar in a stats chart, with the game for a point, and mark it on the plot
- *(wows-query)* List the F key special ability in ship_overview
- *(wows-query)* Resolve ship names written with a leading "the", and September as Sete de Setembro
- *(wows-query)* List AP raw penetration every 5 km out to firing range in ship_shells
- *(wows-query)* Compare the main battery guns of several ships in gun_module_matchups
- *(toolkit)* Keep open folders at the top of the armor viewer sidebar, the unpacker folder tree and the replay listing while their contents scroll past
- *(toolkit)* Re-indexing replays fills in the chart statistics of saved session battles recorded before those statistics were kept
- *(toolkit)* Faintly mark a replay's row in the listing while its tab title in the Replay Inspector is hovered, and date the match in the replay header, with how long ago it was on hover
- *(toolkit)* Keep translations in [Fluent](https://projectfluent.org) files. A `translations/<language>.ftl` file next to the app overrides the messages it names
- *(toolkit)* Word counted text, such as a number of replays or builds, with each language's plural forms
- *(toolkit)* Write on the map with a Text tool in the replay renderer, the tactics board and collab sessions: click, type, then press Enter. `[` and `]` change the text size while the tool is in hand
- *(toolkit)* Mark a measurement on the tactics board with distance marks, as the replay renderer does
- *(toolkit)* Show the whole map again with a double click on the tactics board
- *(toolkit)* List each color scheme of a camouflage that has alternate schemes in the armor viewer and its ship export
- *(toolkit)* Export a ship from the armor viewer in one dialog that starts from the hull, modules and camouflage the viewport shows
- *(renderer)* Draw each ship's main battery and torpedo aim when it is hovered on the map or in its roster row, ring the ship it is locked on to or most likely aiming at, and dim the rest
- *(toolkit)* Pin the replay renderer's focus on a ship from its roster row or with a double click on the map, and list the ship's consumables on its hover card
- *(toolkit)* Open a player's consumables, supports, kills, heavy damage and capture activity from their roster row or the map's ship menu, and seek to an entry by clicking it
- *(renderer)* Fit all twelve players in the team rosters, with dead ships on one line and support buffs and sonar pings as badges
- *(renderer)* Draw submarine sonar pings in a color per submarine, and their marks as arcs on the side of the ship the ping came from, cleared by Damage Control when the pinger is resettable
- *(renderer)* Draw support consumable drops until their buff leaves the target, and list every active buff with its sender, effect and time left when its badge is hovered
- *(renderer)* Animate health bars, sunk ships, wrecks, badges, pings, the score bar and the kill feed at the playback or export speed; `--no-animations` turns it off, and the CLI renders a `--from`/`--to` window
- *(toolkit)* Show the replay renderer's drawing tools in a bar above the map, which can be unpinned into the playback popover, and add a Select button to the tactics board toolbar
- *(toolkit)* List the support consumables each player sent, with their recipients, and those each player received in the Replay Inspector
- *(toolkit)* Collapse the Replay Inspector's chat to give the table the full width
- *(toolkit)* Draw on a watched collab replay with the same tools, shortcuts and undo as your own, unless the host has locked annotations, and show its team rosters, stats panel and own ship ranges from its settings gear
- *(toolkit)* Open the replays and tactics boards a collab host shares by themselves, at most two replays at a time, unless "Disable auto-opening session windows" is on. Open for everyone works either way. The session is left when its host opens five replays within ten seconds
- *(toolkit)* List the tactics boards of a collab session under Shared Windows, with Open and Open for everyone. Open is not offered for a replay or board already open
- *(toolkit)* Open up to four tactics boards at once, each with its own map and drawings
- *(toolkit)* Ping the tactics board, and show the pings of the other participants
- *(toolkit)* Change a capture point's letter on the tactics board, turn a ship being placed with the mouse wheel, pick any color for a drawing, fill a shape by pressing its button again, and hold Shift for a straight arrow
- *(toolkit)* Select search pills with the mouse, with Ctrl and Shift for several, and group, negate or delete them from a row of buttons. Click an and or an or to change it, and a bracket to change or dissolve its group
- *(toolkit)* Pick a search pill's date from a calendar and its ship, player, map or replay group by name, and change its field, relation, operator or class from its menus
- *(toolkit)* List each ship behind a player's dealt, received and spotting damage on the figure's hover in the Replay Inspector. Hold Alt to see dealt and received damage as a share of the other ship's total
- *(toolkit)* Say on an armor plate's hover what the shells of the compared ships do to it
- *(toolkit)* Save or copy the chat from the Replay Inspector's Actions menu
- *(toolkit)* Turn your own ship's ranges on and off from the replay renderer's settings, whose layers are listed under Ship, Trail, Map and HUD
- *(toolkit)* Write player notes over several lines. Ctrl+Enter saves the note from its dialog
- *(toolkit)* Show a player's captain skills, upgrades, signals and modules on their card in the replay renderer, from a Build switch beside Events or the ship menu. An enemy's build needs a replay from their team merged in
- *(toolkit)* Ping the map in the replay renderer, a watched replay or a tactics board with a click on an empty part of it, as well as with the middle button
- *(toolkit)* Mark each collab participant with the color of their pointer and pings
- *(toolkit)* Make Current Match a main tab
- *(toolkit)* Put the ship list at the top of the armor viewer's Analysis tab
- *(toolkit)* Share a replay on ShipBuilds from its menu in the replay list, with player names replaced on request
- *(toolkit)* Say so in the Unpacker and the armor viewer when no game directory is set
- *(toolkit)* Hide the results of battles played in a test ship with a listing option

### Bug Fixes

- *(toolkit)* Match a player to their Twitch login whatever the capitals in their name and however short it is. Logins that only resemble the name are matched far less often, while underscores and words such as `_tv` no longer count as a difference
- *(toolkit)* Read everyone in the monitored Twitch chat rather than the first 100
- *(toolkit)* Say in Settings when the monitored Twitch channel does not exist or its chat cannot be read
- *(toolkit)* Fix the white window on Windows computers that draw with the software renderer
- *(toolkit)* Open the window on machines that fall back to OpenGL instead of crashing at startup, and log why each graphics adapter passed over was refused
- *(toolkit)* Read an opened replay again when the game finishes writing it after the replay tab first read it, so a battle that landed while another tab was shown has its results without opening it again
- *(toolkit)* Read battle results with the result mapping that fits the replay's version rather than an older stored one
- *(toolkit)* List each target's damage by type again when hovering its line under a Replay Inspector damage column
- *(toolkit)* Prevent crashes when opening an armor viewport menu after its pane's opening menu closes, or seeking replay playback from the armor viewer
- *(toolkit)* Keep renderer state valid until its view closes, including pending UI updates and popped-out windows
- *(toolkit)* Prevent stale damage bars at the replay player table's right edge while scrolling
- *(renderer)* Keep ship icons sharp when zooming by drawing their SVG source at the displayed resolution
- *(renderer)* Draw dead ship markers beneath living ships and their labels and status bars
- *(toolkit)* Open the replay renderer directly from a Render button beside Actions in the Replay Inspector
- *(toolkit)* Add a play icon to Render in the Replay Inspector and mark key replay actions in menus.
- *(toolkit)* Show each ship's average base XP in the Stats overview
- *(toolkit)* Align Stats chart points with their game numbers. Show more ticks and gridlines on both axes when the labels have room.
- *(toolkit)* Scale replay player damage dealt and received bars against the highest figure on that player's team
- *(toolkit)* Apply replay renderer player and ship name switches when a baked frame is drawn
- *(toolkit)* Apply replay renderer switches to dead ship labels, armament, the score display, and activity in the stats panel even while playback is paused
- *(toolkit)* Keep replay playback, seeking and zoom controls available while a video renders
- *(toolkit)* Open or close replay player details when a row's text or figures are double-clicked
- *(toolkit)* Make replay player names, clan tags and table values selectable and copyable
- *(toolkit)* Add separate replay player table switches for the damage dealt bar, damage received bar and nation flags
- *(toolkit)* Preserve nation flag proportions in replay player rows

- *(toolkit)* Translate the strings that every language other than English was missing, such as the replay folder tabs, the rating breakdown and the texture export, and translate a few strings that were left in English
- *(toolkit)* Show messages at the bottom right of the main window, above the status bar, so they no longer cover the Play button and the tab strip
- *(toolkit)* Keep the Play button's size and place while the game starts and runs, and show the keyring note under it rather than beside it
- *(toolkit)* Film the saved self ranges on the recording player's ship in a render to a file or the clipboard from the replay list or Search, as the renderer opens with them, rather than every ship's ranges
- *(toolkit)* Wait up to a minute for the player stats service to answer, rather than 30 seconds, and send a request that timed out once more while the service's budget allows
- *(toolkit)* Draw up to three renderer frames at once while a replay plays, so a large or high-density window shows the battle moving every frame rather than repeating a frame while the next is drawn
- *(toolkit)* List the nations, classes and ships an armor viewer search names best first, so a ship searched by its name is not listed below loose matches in other nations
- *(toolkit)* Open a ship in the armor viewer sidebar with a click that leaves its parts folded. Its chevron unfolds them
- *(toolkit)* Draw the ship class icons in the Player Tracker's Current Match roster at their own proportions rather than squeezed into a square
- *(toolkit)* Add the folder picked for an install, a game or a Proton build after the launcher popover or drawer that asked has closed
- *(toolkit)* Stop a popped-out replay renderer, the tactics board and other secondary windows from reading the main window's closed state while the app exits
- *(toolkit)* Undo, redo and open the options rail with Ctrl+Z, Ctrl+Shift+Z and Ctrl+S from anywhere in the armor viewer, and leave Ctrl+Z to a focused text field
- *(toolkit)* Take the double-click time and distance and the wheel's line height in the armor viewer from the desktop settings
- *(toolkit)* Skip replays on the unreadable list when sharing, and add a replay that will not parse to it
- *(toolkit)* Record a shared replay as sent only when ShipBuilds accepts it, so a refused or failed upload is sent again later
- *(collab)* Show a peer's pointer only on the replay or tactics board it is over, in the desktop apps and the web client
- *(collab)* Show another peer's pointer under that peer's name in a desktop app that joined a session, rather than as the host's pointer
- Keep the replay index matching when the install folder is picked through another path to the same directory, such as a symlinked mount point
- *(launcher)* End the Wine processes left in the toolkit's prefix when a game signed in through the toolkit exits or is stopped, so the session does not stay running after the game
- *(toolkit)* Read the Player Tracker tables again when a battle is recorded while the tab is open, and run a search again when a battle that lands in a watched folder is indexed. A battle recorded during an indexing pass is read once the pass ends
- *(toolkit)* Keep the player table's scroll position, selection and keyboard row when a column filter or the language changes
- *(toolkit)* Keep the player table's other rows and their open tooltips when a rating table, Twitch lookup or stat hide changes one row
- *(toolkit)* Leave a player table row open or closed on a double click on its chips or detail, and selected as it was on a press on a chip or in the detail
- *(toolkit)* Read open replays again after a language change, so their ship names, classes, bot names, builds, achievements and ribbons are in the new language
- *(toolkit)* Draw a replay's icons and tab flag from the build it was read through, and from the newest build only what that build lacks, so old replays keep retired module and skill icons
- *(toolkit)* Keep the replay listing scrolled where it was, with its keyboard cursor and shift anchor, when a battle lands, the folder is read again or game data loads
- *(toolkit)* Keep a replay listing group closed and selected when its count or results change, and keep the rows' index facts while a listing is read again rather than showing them unindexed
- *(toolkit)* Fade a landed battle's row glow once from its arrival, rather than glowing again when the row is built again before the glow is over
- *(toolkit)* List, index and watch the replays in the subfolders of an opened or dropped replay folder
- *(toolkit)* Index the battles played while the app was closed as it starts, and export those with results when auto-export is on, rather than waiting for a manual index build
- *(toolkit)* Read a battle that lands once for its index rows, export, data-sharing contribution and session stats rather than once for each, and read it again after a wait when the game is still writing it
- *(toolkit)* Zoom the tactics board toward the reader's wheel turn at the replay renderer's rate
- *(toolkit)* Stop a seek from the armor viewer's incoming fire into a closed replay renderer from reading its closed state
- *(toolkit)* Finish a renderer video export when its viewport or window is closed, and say where the video was saved or that it was copied
- *(toolkit)* Say a replay renderer's timeline has no events when they cannot be read, rather than reading for ever
- *(toolkit)* Refresh the renderer's Previous and Next event buttons as playback passes an event
- *(toolkit)* Give the replay renderer the keyboard as it opens and after it is popped out
- *(toolkit)* Show your own pings in the replay renderer, also without a collab session
- *(toolkit)* Keep the battle on screen and playing while the replay renderer bakes it again, and draw the first frame with the saved defaults
- *(toolkit)* Build the replay renderer's roster and stats canvas off the UI thread
- *(toolkit)* Bring forward a popped-out replay renderer when its replay is rendered again, rather than baking it a second time
- *(toolkit)* Withdraw the replay renderer's export buttons during a collab session
- *(toolkit)* Draw the replay renderer's frame at the screen's own pixels, so its text, lines and shapes stay sharp in a large window or on a HiDPI screen, and draw it again when the window is resized while paused
- *(toolkit)* Play replays in the renderer at thirty frames a second at every speed, with ships, planes, shells, torpedoes, smoke and capture progress moved between the stored frames, and keep 1x at real time on long battles. Seeks and event jumps land on the exact time, so Next event moves on from an event between stored frames. Exported videos move the same things between frames
- *(toolkit)* Pace the hover preview by the window's clock, so it no longer falls behind 15 frames a second
- *(toolkit)* Record the players in every replay put in the index in the Player Tracker, mark division mates, and make the tracker's Populate button fill it from the replay index
- *(toolkit)* Keep dragging an arc's range slider in the armor viewer past the first step
- *(toolkit)* Rate replays indexed without a personal rating table once the table arrives
- *(toolkit)* Show a newly landed battle's personal rating and match contribution without a relist
- *(toolkit)* Stop treating every enemy icon as spotted in a playback merged with another team's recording
- *(toolkit)* Keep folder checks, listings and thumbnails responsive while replay bakes, indexing passes, downloads and other long jobs run
- *(toolkit)* Keep replay export ship data attached after roster sorting
- *(toolkit)* Show personal rating only for Random and Ranked battles: other battle types show a dash that explains why, and ratings stored for them are cleared from the replay index
- *(wowsunpack)* Apply the historical IFHE penetration coefficient in archived builds
- *(wows-query)* Direct total side armor questions to full citadel plate stacks
- *(toolkit)* Offer beta updates only to beta builds, and on Windows only once the release's archive is uploaded
- *(wows-query)* Describe torpedo damage falloff as linear between distanceOfDamage points
- *(build)* Link the macOS app against the system libiconv rather than a Nix store copy, so it starts on a Mac without Nix
- *(toolkit)* Open each window on a connected screen at a size that fits it. A window closed while minimized or on a screen no longer connected opened off every screen, and a window closed while maximized restored to the size of the whole screen with its edges off it. Window positions saved by earlier versions are not used
- *(toolkit)* Open a window closed while maximized or full screen on the screen it was on, rather than the screen it was last seen restored on
- *(replays)* Load event and operation battles such as Bermuda Triangle again, which showed no battle because their mission data was read short, and read long strings in their full length
- *(toolkit)* Draw the armor viewer on devices that use OpenGL
- *(toolkit)* Open the tactics mode picker's list on a press as well as on typing
- *(toolkit)* Read the capture layouts the tactics mode picker offers from replays of every game version, each with the build it was recorded on
- *(toolkit)* Draw a map picked on the tactics board after its picker closes
- *(toolkit)* Read the premium types and reward modifier groups of a replay's credits breakdown from the game's constants
- *(toolkit)* Treat a game build folder an update left behind as not installed, so its replays are offered the game data download and load from the game data cache
- *(wowsunpack)* Composite camouflage textures and declare their texture transforms correctly in glTF ship exports
- *(toolkit)* Write a build's game data once when many replays ask for it at once, and keep the game data store from deleting a dump while it is written
- *(replays)* Name the consumables of 15.5 and later clients
- *(replays)* Read a 15.11 replay whose pickle names a far memo id without trying to allocate up to that id
- *(toolkit)* Report a panic in background work as that feature's error, logged with a backtrace, rather than raising it on the UI thread and closing the app
- *(toolkit)* Release cached game data, previews and renderers when memory runs short, keep smaller caches for the rest of the session, and refuse a build load that does not fit with a message rather than running out of memory
- *(toolkit)* Download game constants through the proxy set in Settings, with a time limit, and report a failure in one line
- *(toolkit)* Point the Discord menu entry at an invite that works
- *(toolkit)* Drop shells cast by hand in the armor viewer at their ballistic fall angle rather than nearly flat
- *(toolkit)* Keep the armor viewer's armor shown by default after hiding a single plate or zone
- *(toolkit)* Judge an overpenetrating shell in the armor viewer's incoming fire once, where it entered, and list only the attackers that hit
- *(toolkit)* Place a splash burst where the hull was clicked when the armor viewer's ship is rolled
- *(toolkit)* Save the armor viewer defaults from the pane whose settings changed
- *(toolkit)* Open `.cfg`, `.log`, `.csv`, `.md` and `.jpeg` files and names in capitals in the Unpacker, and say why a file cannot be shown
- *(toolkit)* Queue a large Unpacker listing without holding the window
- *(toolkit)* Find a tracked player by a former name
- *(toolkit)* Color Current Match's Seen count by the encounters in the chosen time period
- *(toolkit)* Hide the Twitch login of a player seen in chat in Current Match while player names are anonymized
- *(toolkit)* Stop watching Twitch chat and say so when the token expires, and try a channel lookup that failed again rather than watching your own channel
- *(toolkit)* Draw the Personal Rating and Win Rate line charts saved by the egui app rather than leaving them empty
- *(toolkit)* Sort the Search tab's Mode column by the mode shown
- *(toolkit)* Record a search run with the Search button in the history, undo a recalled one with Ctrl+Z, and delete a pill from its menu without selecting it first
- *(toolkit)* Offer the operator a field was last given when completing a search
- *(toolkit)* Render a replay from the list with the recordings merged in its open tab, and keep those of a renderer that is already open
- *(toolkit)* Show enemy captain skills and build links in the replay player table when recordings are merged
- *(toolkit)* Write a personal rating that arrived after a replay was opened to its export
- *(toolkit)* Share column changes between open replay tables, and keep the replay list's width between runs
- *(toolkit)* Report replay and Unpacker exports in a message rather than leaving their text beside the buttons
- *(toolkit)* Remove the Show Entity ID setting, which did nothing
- *(toolkit)* Translate more strings that stayed in English
- *(toolkit)* Send ship icons and game fonts to web clients in a collab session
- *(toolkit)* Join a collab session from the clipboard when the token field is empty, and refuse a damaged token before connecting
- *(toolkit)* Pan the replay renderer's map with a drawing selected, move a drawing under the pointer as it is dragged, and leave undo alone when it is only clicked
- *(toolkit)* Ask where to save a video before the renderer shows export progress
- *(toolkit)* Refuse the drawing tools' keys while the collab host has locked annotations
- *(toolkit)* Clear a shared tactics board when the peer who shared it closes it
- *(toolkit)* Share a replay in a collab session with the map art of its own build and the map's name in your language
- *(toolkit)* Delete a rendered video's temporary files when the clipboard refuses them
- *(toolkit)* Start on the software renderer after a launch that never drew its window, such as when a graphics driver hangs. A message says so and can switch back to the graphics card for the next start. An update tries the graphics card again
- *(toolkit)* Open a replay from the Search tab in a new tab, or its open one, rather than in place of the replay being shown
- *(toolkit)* Draw every ship's ranges when Ship Ranges is turned on and no ship's were chosen, rather than none, and open a viewport with the same ranges as a batch render
- *(toolkit)* Open the incoming fire log when a ship is opened in the armor viewer from a replay, and keep it when another pane loads a ship
- *(toolkit)* Undo a search right after pressing Enter, and carry out Flip and/or and Ungroup from a pill's menu
- *(toolkit)* Send a moved or turned tactics board drawing to a collab session once, when it is let go
- *(toolkit)* Sign in to the game launcher through the proxy set in Settings
- *(toolkit)* Count only the other participants as connected to a collab session
- *(toolkit)* Remove the Player Tracker's Clear Stats button, which left every player from an indexed replay in the list
- *(toolkit)* Read replays whose extension is in capitals in the replay list, the index, statistics and sharing
- *(toolkit)* Copy the latest log without holding up the window
- *(toolkit)* Remove the Refresh Persisted Replay Data command, which did what Force Re-index Replays: All and the Settings rebuild do

### Performance

- *(renderer)* Composite the map layer onto each rendered frame in about a tenth of the time, which takes a third to nearly half off each frame of the replay renderer and of exported videos
- *(toolkit)* Hold at most two builds of game data, and share fonts, icons and repeated draw-command text between renderers and frames, which takes about a third off the memory the app uses with a replay, its renderer and hover previews open
- *(toolkit)* Parse translation catalogs on first use, and write the GameParams cache without copying the params

## [1.0.1] - 2026-08-12

### 🚀 Features

- *(toolkit)* Always offer the ignore-cache ShipBuilds batch
- *(wowsunpack)* Count translation catalog swaps on the metadata provider
- *(toolkit)* Judge whether replay constants belong to a build
- *(toolkit)* Read and install a user-supplied constants.json
- *(toolkit)* Let a forced re-index rewrite every stored value
- *(toolkit)* Import a constants.json and refresh persisted replay data from the palette
- *(data-mgr)* Report why a constants fetch failed instead of discarding it
- *(toolkit)* Route HTTP through the configured system or manual proxy
- *(toolkit)* Send GitHub and Twitch requests through the configured proxy
- *(toolkit)* Copy the newest log to the clipboard from the palette

### 🐛 Bug Fixes

- *(toolkit)* Parse translations at startup instead of compiling them in
- *(toolkit)* Detect end-of-battle from the packet stream, not the report
- Fix some entity-related packet fields + parse more BigWorld protocol info
- *(toolkit)* Withhold results decoded with constants from another build
- *(toolkit)* Fit constants by release, not by build number alone
- *(toolkit)* Keep stored results when a pass cannot vouch for them
- *(toolkit)* Tighten proxy client scoping, redirect handling, and credential redaction
- *(toolkit)* Source the not-found log message from a translation key
- *(toolkit)* Stop rebuilding on cached constants and align mismatch checks with ConstantsFit
- *(toolkit)* Rebuild dump-resolved builds whose on-disk constants already fit
- *(data-mgr)* Model split depot manifests
- *(entity_spec)* Handle FLOAT64 which caused crash in version 15.7
- *(data-mgr)* Download split game depots
- *(data-mgr)* Allow local game source selectors
- *(data-mgr)* Tolerate stale local builds
- *(data-mgr)* Address multi-depot review
- *(ci)* Attempt to fix linux/mac builds
- Disable prefer-post-quantum
- *(wows-data-mgr)* Fix issues with game version manifest + being unable to specify versions with --game-dir

### ⚡ Performance

- *(toolkit)* Cache replay listing state across frames

## [1.0.0] - 2026-08-08

### 🚀 Features

- *(wowsunpack)* Parse isTileflage on Exterior params
- *(armor-viewer)* Resolve and store camo schemes on load
- *(armor-viewer)* Add camo dropdown and apply selected camo to the hull
- *(armor-viewer)* Render camouflages on ship models
- *(camo)* Lazy camouflage texture loading
- Render ship misc parts (propellers, boats, deck fittings)
- *(insights)* Add egui-free battle-report model types
- *(insights)* Add NormalizedBattleReport builder
- *(toolkit)* Build NormalizedBattleReport in UiReport
- *(replayshark)* Constants resolver with approximate-match classification
- *(replayshark)* Battle-results dump command
- *(gpui-port)* Compile-spike window on stock gpui + gpui-component
- *(gpui-port)* Top-level tab strip with tab switching
- *(gpui-port)* Pin theme to egui dark palette and zoom scale
- *(config)* Extract shared SQLite config crate
- *(gpui-port)* Load window geometry, zoom, and settings from the shared DB
- *(gpui-port)* Replay report presentation model from normalized data
- *(gpui-port)* Replay columns + number formatting
- *(gpui-port)* Replay table sort model
- *(gpui-port)* Custom virtualized player table (collapsed rows)
- *(gpui-port)* Player table cell parity (colors, NDA, icons, hovers)
- *(gpui-port)* Expandable player rows
- *(gpui-port)* Expanded row content (achievements, ribbons, build, consumables, damage breakdown)
- *(gpui-port)* Replay file grouping model
- *(gpui-port)* Replay file browser tree
- *(gpui-port)* Background replay parse into the table model
- *(gpui-port)* Replay inspector tab (browser + dock + per-replay view)
- *(gpui-port)* Replay chat view
- *(gpui-port)* Preload game data at startup with GameParams cache
- *(gpui-port)* Translate replay listing ship/map names
- *(gpui-port)* Wire class/skill/nation/ribbon icons from game data
- *(gpui-port)* Wire replay inspector debug mode
- *(gpui-port)* Replay inspector header toolbar (manual open, auto-load, filters)
- *(gpui-port)* Replay table actions menu (open/copy links)
- *(gpui-port)* Content-based column auto-sizing
- *(gpui-port)* Per-column-aligned expanded rows
- *(gpui-port)* Armor viewport - owned wgpu device, offscreen readback into gpui image
- *(gpui-port)* Armor viewport camera + nav gizmo (gpui input, on-demand render)
- *(gpui-port)* Armor viewer ship assets + catalog
- *(gpui-port)* Armor viewer single-pane ship display
- *(gpui-port)* Armor thickness legend
- *(gpui-port)* Armor plate picking, tooltip, hide/show
- *(gpui-port)* Armor visibility popover + undo/redo
- *(gpui-port)* Armor display-settings popover (edges, waterline, opacity, lighting)
- *(gpui-port)* Armor viewer hull mesh display + hull visibility popover
- *(gpui-port)* Armor viewer camo picker + compositing
- *(gpui-port)* Armor viewer hull LOD/upgrade/module reload
- *(gpui-port)* Armor viewer shared gpu device + dock scaffold
- *(gpui-port)* Armor viewer multi-pane comparison split
- *(gpui-port)* Armor viewer camera mirror, settings sync, compare-clone
- *(gpui-port)* Armor viewer GLB model export
- *(replays)* Typed ship detection flags
- *(replays)* Decode the submarine hydrophone channel
- *(replayshark)* Add query roster
- *(wowsunpack)* Add Vehicle::is_test_ship, reuse in insights
- *(settings)* DataSharingMode enum with no-escalation migration
- *(replays)* Pure upload-decision with test-ship fail-safe
- *(replays)* Upload raw replays or build data per sharing mode
- *(ui)* Data-sharing mode selector and consent dialogs
- *(index)* Add replay index schema migration
- *(index)* Domain types, rows, and MatchFilter
- *(index)* Source (group) queries
- *(index)* Ingest upserts and per-source arena ledger
- *(index)* Search_matches match-level predicates and recent_matches
- *(index)* EXISTS predicates and player/ship match helpers
- *(index)* Distinct player and self-ship facet queries
- *(index)* Mapper from parsed replay to index rows
- *(index)* Write-index orchestration and live ingestion hook
- *(index)* Panic-isolated reconcile primitives with tests
- *(index)* Merge panic-resilient index backfill into startup replay scan
- *(index)* Player-tracker reconciliation and on-demand reindex
- *(index)* Index results-absent (left-early) replays on both paths
- *(palette)* Add egui-palette dep, PaletteAction, sigil parsing
- *(search)* Tab::Search with MatchFilter filter bar
- *(search)* Results table with open-replay via replay_path
- *(palette)* Facet cache and entry sourcing
- *(palette)* Hotkey, modal render, and action dispatch
- *(palette)* Player-tracker Find matches action
- *(search)* Query model types for the chip builder
- *(search)* Dynamic SQL builder and search_by_query
- *(search)* Bounded case-insensitive player/ship search queries
- *(search)* Chip-based query builder UI
- *(palette)* Cascading modes with on-demand bounded sourcing
- *(search)* Subject-scoped stat fields, date picker, default-open draft
- *(search)* Persist query across restarts; horizontal group layout
- *(index)* Per-player disconnect column and Disconnected filter
- *(replays)* Add force_reindex backfill for pr/disconnected on already-indexed replays
- *(index)* Stream-sniper detection
- *(game-params)* Extract hull burnNodes and length
- *(models)* Resolve per-hull fire-section geometry
- *(models)* Cache fire-section geometry per game build
- *(battle-world)* Log burningFlags burn-bit transitions
- *(battle-world)* Log self ribbons with timestamps
- *(battle-world)* Record AOI presence windows and hit history
- *(battle-world)* Carry fire-analysis logs into BattleReport
- *(insights)* Expose a resolved build's raw modifier list
- *(insights)* Map an impact position to a fire section
- *(insights)* Per-victim burn-state and damage control tracks
- *(ttx)* Expose the small-projectile caliber threshold
- *(insights)* Effective fire chance analysis
- *(insights)* Headless fire-chance resolver and corpus measurement
- *(replay)* Compute effective fire chance for the self player
- *(replay-ui)* Show effective fire chance under the player row
- *(insights)* Count every same-tick section hit, drop the aggregate fire rate
- *(insights)* Restructure the effective fire chance breakdown
- *(insights)* Log every artillery salvo so HE shells fired is a real count
- *(insights)* Narrow total hits to HE hits on a ship before the eligibility split
- *(fire-chance)* Explain every uncredited SetFire ribbon, and move the breakdown into its own expander
- *(theme)* WCAG contrast maths for the theme layer
- *(theme)* Graphite & Bone palette and contrast-enforced semantic colours
- *(theme)* Graphite & Bone egui and egui_dock styles
- *(theme)* Theme choice with settings, palette and persistence
- *(theme)* Render personal rating as a legible badge
- *(ui)* Migrate replay_parser to semantic colour roles
- *(ui)* Tinted personal-rating chip replaces full-saturation badge
- *(search)* Icon buttons, horizontal filter row, editable chips, connector above groups
- *(search)* Player-or-clan substring field and clearer player lock-in
- *(player-tracker)* Typed live match roster with name-based history join
- *(player-tracker)* Non-closeable historical and current match sub-tabs
- *(replay-inspector)* Click-to-copy twitch chip, shared with the tracker
- *(player-tracker)* Team-split current match roster with ships and history
- *(player-tracker)* Collapsed historical rows with an expandable notes detail row
- *(player-tracker)* Widen the historical detail block to the row
- *(index)* Per-match clan corrections and indexed arena coverage queries
- *(player-tracker)* Clans sub-tab breaking encounters down by clan
- *(player-tracker)* Clans time-range selector, drop the attribution line
- *(player-tracker)* Division-mate toggle shared by Historical and Clans
- *(player-tracker)* Default sub-tab order puts Clans before Current Match
- *(player-tracker)* Mark division mates per encounter, not per account
- *(replay-ui)* Collapsible replay listing with a caret rail
- *(timeline)* Add events-only extraction and cross-perspective merge
- *(replay-ui)* Match timeline window in the replay inspector
- *(replay-ui)* Make the whole collapse rail a click target
- *(index)* Add per-source row summaries for the replay listing
- *(replay-ui)* Pure two-line listing row assembly
- *(replay-ui)* Mtime freshness check for listing rows
- *(replay-ui)* Load listing row summaries off the UI thread
- *(replay-ui)* Draw two-line listing rows from the replay index
- *(replay-ui)* Re-index listing rows whose file changed since indexing
- *(command-palette)* Add Open replay file... entry
- *(index)* Add race-safe ensure_source for any source kind
- *(index)* Add relocate_source and forget_source
- *(replay-listing)* Name division mates in the row hover tooltip
- *(replay-ui)* Add workspace-scoped egui id helpers
- *(replay-ui)* Closeable per-workspace replay tabs
- *(replay-ui)* Shorten workspace roots for tab titles
- *(replay-ui)* Open a replay directory as a workspace
- *(data-mgr)* Plan a deduplicated multi-build download
- *(replay-ui)* Tell missing game data apart from unreadable replays
- *(replay-ui)* Offer to download missing game builds
- *(data-mgr)* Verify object hashes and name the build a corrupt object breaks
- *(replay-ui)* Stream and index an imported directory as it loads
- *(replay-ui)* Search a replay directory from its tab
- *(replay-ui)* Pair a build with the version that qualifies it
- *(replay-ui)* Answer build availability without loading the build
- *(replay-ui)* Scan a replay directory before reading it
- *(replay-ui)* Report which stage an opening directory is in
- *(replay-ui)* Walk a replay directory once, one build at a time
- *(cli)* Validate update finalization targets
- *(cli)* Recognize the legacy updater argument form
- *(cli)* Add clap definitions and invocation resolution
- *(cli)* Attach the parent console for command line output
- *(cli)* Route update finalization through the command line
- *(armor-viewer)* Let the display settings reopen the thickness legend
- *(viewport-3d)* Sample a camo layer over the albedo in the shader
- *(settings)* Keep settings-error toasts on screen
- *(settings)* Colour the twitch token button by state
- *(armor-viewer)* Narrow the armor thickness legend
- *(search)* Add the query AST and field metadata
- *(search)* Compile match-level query terms to SQL
- *(search)* Compile roster quantifiers to correlated subqueries
- *(search)* Compile free-text query terms
- *(search)* Add search_by_ast with real-sqlite coverage
- *(search)* Parse single query terms with spanned errors
- *(search)* Parse boolean structure with winnow
- *(search)* Parse quantifiers, scope sugar, and relative dates
- *(search)* Print queries back to their canonical text form
- *(query-bar)* Render human-readable pill text for query terms
- *(query-bar)* Flatten a query tree into a token stream
- *(query-bar)* Selection model and boolean tree edits
- *(query-bar)* Line breaking with nested bracket spans
- *(query-bar)* Suggestion ranking and query presets
- *(query-bar)* Navigation, append, and operator edits the widget needs
- *(query-bar)* Pill, bracket, and error-underline painting
- *(query-bar)* The wrapping pill editor widget
- *(search)* Rewrite the Search tab onto the query bar
- *(theme)* Mark the active dock tab with a bone bar
- *(theme)* Divide neighbouring dock tabs with a rule
- *(collab-egui)* Derive minimap canvas geometry from render options
- *(collab-egui)* Add the MinimapView frame-painting widget
- *(renderer)* Decimate a bounded preview track from the frame pass
- *(renderer)* Bake a preview track with a single forward pass
- *(renderer)* Cache preview tracks behind a dwell gate
- *(replay)* Loop a minimap preview when hovering a replay row
- *(query-bar)* Split pill text into filter, operator, and value segments
- *(query-bar)* Carry pill segments through the token stream
- *(query-bar)* Segment-scoped suggestion sources
- *(query-bar)* Re-derive a term when its field changes
- *(query-bar)* Size a pill from its segments
- *(query-bar)* Paint and hit-test pill segments
- *(query-bar)* Edit pills by segment
- *(core)* Type the game's GAME_MODE table
- *(index)* Store the numeric game mode
- *(search)* Filter on a typed game mode
- *(query-bar)* Picking a filter builds a pill
- *(query-bar)* Double-click a pill to edit it as text
- *(search)* Surface the game-mode re-index gap in the search tab
- *(query-bar)* Edit a pill's value in the pill
- *(query-bar)* List a value's options under its inline box
- *(search)* Sort the results table by column
- *(search)* Copy a replay's path, and colour the result and PR
- *(export)* Opt-in armor, texture LOD tiers, and shared part grouping
- *(export)* Derive the texture tier from --lod
- *(search)* Preview a result's map on hover
- *(search)* Filter a roster by personal rating band
- *(search)* Open a replay as a sub-tab in its own workspace
- *(query-bar)* Undo and redo the query's committed edits
- *(query-bar)* Hang a date picker under a date value box
- *(query-bar)* Seed a new filter from what the field was last used with
- *(wows-core)* Band a win rate on the personal-rating ladder
- *(wows-replays)* Read a replay whose packet stream is still being written
- *(wows-replays)* Read the arena roster off onArenaStateReceived without a full decode
- *(toolkit)* Add the match-stats wire types
- *(toolkit)* Add the match-stats client with a local rate limiter
- *(render)* Pin one vendor's GPU driver, and fall back when a launch hangs
- *(toolkit)* Carry live-match identities and stats state on the player tracker
- *(toolkit)* Resolve the live roster from temp.wowsreplay and fetch its stats
- *(player-tracker)* Show win rate, PR and battles on the current-match roster
- *(player-tracker)* Link current-match players to wows-numbers and shipbuilds
- *(player-tracker)* Add a debug picker that treats a replay as the current match
- *(player-tracker)* Add current-match stats views
- *(toolkit)* Add ShipBuilds batch palette actions
- *(toolkit)* Upload open replay sources to ShipBuilds
- *(toolkit)* Show ShipBuilds batch upload progress
- *(toolkit)* Make the game data download offer usable at scale
- *(toolkit)* Show average damage and per-ship PR on the live roster
- *(replayshark)* Add bench subcommand for parser profiling
- *(wows-replays)* Game-data context for the replay parsing layer
- *(toolkit)* Block third-party code from loading into the process
- *(toolkit)* Let the user choose whether to block unsigned code
- *(toolkit)* Lead exported video names with the battle timestamp
- *(toolkit)* Gate raw replay uploads on end-of-battle results

### 🐛 Bug Fixes

- *(app)* Keep the auto-updater from grabbing the CLI tools zip
- *(wowsunpack)* Discover universal camos via MSkin isTileflage, skip death skins
- *(armor-viewer)* Reset camo on ship load, guard tiled UV, doc + import cleanup
- *(armor-viewer)* Resolve camo schemes regardless of the textures export flag
- *(armor-viewer)* Render camo picker inline so it does not dismiss the hull popover
- *(insights)* Restore full UiReport parity in NormalizedBattleReport (self spot/potential fallback, CV hits, full breakdowns, bot names, object-gate)
- *(insights)* Make fires/floods/citadels/crits Option to match UiReport presence
- *(toolkit)* Zip normalized players to entities positionally, not by non-unique db_id
- *(replayshark)* Input-count output shape, batch panic isolation, output tests
- *(battle-world)* Loss carries the actual winning team id, not hardcoded 1
- *(gpui-port)* Pin zed revs, surface DB-load errors, tab flex, zoom slider
- *(gpui-port)* RI M1 parity - uncolor ObservedDamage, PR computation, skill markers
- *(gpui-port)* Table parity - plain name fallback, sticky columns, theme mono font
- *(gpui-port)* Expanded-row parity - caret stop_propagation, exact headings, ammo breakdown
- *(gpui-port)* Browser parity - selection color, copy-path menu, tracing init, scan error type
- *(gpui-port)* Per-build game-data cache lock + replay-open dedup
- *(gpui-port)* Remove browser flags (creative liberty), fix subribbon path, async icon decode
- *(gpui-port)* Expanded ribbons/achievements horizontal wrap layout
- *(gpui-port)* Subtle egui-style tree selection highlight
- *(gpui-port)* Expanded ribbons/achievements vertical icon+label rows, tight spacing
- *(gpui-port)* Debug mode via Ctrl+Shift+D global shortcut + notice
- *(gpui-port)* Actions raw-metadata viewer, drop dead flag loader + extra filters
- *(gpui-port)* Tune expanded ribbons/achievements spacing to egui
- *(gpui-port)* Armor viewport drag-threshold + continuous WASD + input gating
- *(gpui-port)* Armor viewer stale-load race + lazy assets load + legend color truncation
- *(gpui-port)* Replay inspector ribbon aspect ratio + column auto-size slack
- *(gpui-port)* Armor viewer stale tooltip, context-menu overlap, toggle_part plate-clear parity
- *(gpui-port)* Auto-size columns to expanded-row content (skill grid, consumables)
- *(gpui-port)* Armor viewer camo id stability, reload invalidation, popover order, visibility defaults
- *(gpui-port)* Armor viewer dock re-render on close, textured GLB export, pane-activation docs
- *(gpui-port)* Armor viewer skip reload of already-loaded ship, snapshot export target
- *(replays)* Stop the filesystem watcher thread dying on a send panic
- *(replays)* Parse freshly written replays off the UI thread with retry
- *(settings)* De-escalate on downgrade opt-out; clarify migration copy
- *(index)* Interpolate sqlx source in IndexError; add record_paths_in_source
- *(replays)* Only blacklist hard parse failures and panics, not transient conditions
- *(player-tracker)* Exclude self account from index-based populate
- *(config)* Bind enum db-str codecs instead of hardcoded SQL literals
- *(palette)* Close the modal on pick and dismiss
- *(search)* Honor chip op for Tier and Class predicates
- *(search)* UI polish for chip builder and player tracker
- *(replays)* Populate Personal Rating at index time, not only on UI draw
- *(ttx)* Use the real 160mm small-projectile threshold
- *(models)* Check BurnNodeIndex on deserialize
- *(models)* Reject fire-node and burnNodes disagreements instead of truncating
- *(models)* Key the fire-section cache on derivation and node count
- *(ttx)* A projectile without a caliber is small; drop unused hull_length_m
- *(battle-world)* Document BurnStateLog's AOI gap and ordering contract
- *(battle-world)* Sort RibbonLog events per packet, document ribbon-log gaps
- *(battle-world)* Stop opening presence windows on arena-state seed
- *(battle-world)* Cover presence/hit_history in the report test, complete ribbon-gap doc
- *(replays)* Read burningFlags leniently across game versions
- *(battle-world)* Baseline burn state at create, close presence on despawn
- *(insights)* Unrecognized DCP activations must not resolve as Down
- *(insights)* Decide the secondary contest on hits, not on outcomes
- *(insights)* Widen the secondary contest to the full hit-to-hit window
- *(insights)* Place fire sections in the right space, and bound open presence
- *(wowsunpack)* Bump GameParams cache format version for the burn-node schema
- *(replay-ui)* Address review findings on the fire-chance breakdown
- *(insights)* Remove outcome-conditioned bias from effective fire chance
- *(fire-chance)* Render the expected per-hit rate, gate the block on NDA
- *(battle-world)* End a presence window at a mid-window silence
- *(insights,toolkit)* Refuse a hit whose victim pose is unknown
- *(insights)* Prove DCP down from a work-time observation window
- *(replay-ui)* Translate victim ship names and lay the block out
- *(replay-ui)* Resolve victim ship names by index, not by name
- *(battle-world)* Give BattleReport::players a stable order
- *(replay-ui)* Let the whole fire-chance row take the hover
- *(insights)* Resolve a shell's victim per hit, gate the hull axes apart, refuse terrain hits
- *(insights)* Expect observable fires, saturating per section and tick
- *(core)* Replay world units are 30 meters, not 15
- *(insights)* Name the unplaceable-impact exclusion for what it means
- *(replay-ui)* Stop the name column truncating expanded sections
- *(replay-ui)* Stack the fire-chance figures instead of one wide line
- *(replay-ui)* Put expected beside observed
- *(theme)* Correct readable_on fallback doc + add reachability test
- *(theme)* Cover faint/selection row surfaces in contrast test, adjust affected colours
- *(theme)* Square the dock tab bar and fix invisible dragged separator
- *(theme)* Visible drag-drop overlay highlight for dock tabs
- Remove section-divider comments from personal_rating tests
- *(ui)* Restore true historical export fallback colours, drop draw-loop expect, cover PlayerTint precedence
- *(theme)* Migrate realtime armor viewer to semantic colours
- *(theme)* Stop borrowing warn for the realtime armor viewer's active-row tint
- *(theme)* Theme all seven egui_dock TabStyle interaction variants
- *(ui)* Match Stats tab copy/delete button heights
- *(ui)* Repair contrast regressions on Settings tab and Session button
- *(ui)* Retune armor.pen polarity and add crown_host/crown_cohost/notice roles
- *(ui)* Remaining theme audit fixes (export colour, selection cue, links, playhead tint, theme seed, guard list)
- *(ui)* Soften dark mode contrast, raised active dock tab, crown_cohost site
- *(search)* Vertical group body (indent panic) and focus replay tab on open
- *(theme)* Retire widgets.active inversion breaking strong_text_color app-wide
- *(player-tracker)* Match roster staleness to resolved params, drop roster clone
- *(player-tracker)* Span the viewport with the historical detail block
- *(player-tracker)* Plain-language empty state for the current match roster
- *(player-tracker)* Keep the historical detail block inside the Player column
- *(player-tracker)* Key the clan breakdown cache on encounter ingest
- *(player-tracker)* Keep the clans member list inside the Clan column
- *(player-tracker)* Read a NOT NULL clan as NOT NULL, reword member matches
- *(player-tracker)* Key the clan cache on the resolved window
- *(ui)* Stop the dock take-and-put-back dirtying persisted state
- *(player-tracker)* Pick the cell's region by its left edge
- *(player-tracker)* Drop the no-op division-sync latch release on Clear Stats
- *(replay-ui)* Remove replay listing left padding
- *(timeline)* Invalidate the cache on merge, put the caret on the divider, dedup caps by index
- *(replay-ui)* Stop the listing tree drawing into a collapsing panel
- *(replay-ui)* Let the timeline event list fill the window width
- *(replay-ui)* Guard the listing tree on the clip rect, not the panel width
- *(replay-ui)* Drop historical-framing comment, fix vacuous kill-count assertion
- *(replay-ui)* Add missing test case for both mtimes absent
- *(replay-ui)* Paint listing rows at the font row_height reserves for, avoid a per-frame summaries clone in the ungrouped path
- *(replay-ui)* Panic-isolate and blacklist-guard the live NewReplay/ModifiedReplay parse handlers
- *(replay-ui)* Correct virtualized row height, defer panel auto-size, and stop redundant reindex/reload work
- *(replay-ui)* Fix grouped-tree row clipping, iconify the stats line, drop the outcome glyph
- *(replay-ui)* Tooltip the icon-only stats line in grouped listing rows
- *(replay-ui)* Drop the skull glyph and disambiguate the row timestamp
- *(index)* Constrain source uniqueness and collapse duplicate live sources
- *(index)* Make the surviving row genuinely the better one when live sources disagree
- *(index)* Resolve an existing Live source across the single-live-index conflict path
- *(index)* Describe SourceCreationFailed's construction condition, not its likelihood
- *(index)* Boundary-check relocate_source prefixes, reject nested roots, structure root-ownership error
- *(replay-ui)* Scope player row expansion state to its own report
- *(replay-ui)* Salt row expansion with a per-report counter, not arena id
- *(replay-index)* Tighten source-uniqueness docs and test coverage
- *(replay-ui)* Hoist the live workspace out of the map, route summary handlers by workspace id
- *(replay-ui)* Unify workspace accessor resolution, type the request slots, and cover reset
- *(replay-ui)* Route live-directory writes to the live workspace
- *(replay-ui)* Load each workspace's own summaries
- *(replay-ui)* Draw each replay tab from its own workspace
- *(replay-ui)* Scope the no-reentrancy comments correctly, keep floating windows redrawing when a tab's workspace closes mid-frame
- *(replay-ui)* Stop hoisting the floating-window calls, keep them after the dock write-back on both paths
- *(replay-ui)* Report ingest prerequisites and panics, pin title-label tests
- *(replay-ui)* Keep one workspace per frame and per pending request
- *(data-mgr)* Tell an unreachable build apart from an unpublished one
- *(replay-ui)* Give the download offer a way out and stop it hiding replays
- *(replay-ui)* Release a stuck reingest and tighten its tests
- *(data-mgr)* Bound the corrupt-object message and stop claiming an audit that did not run
- *(replay-ui)* Keep ingest progress moving and cover the indexing step
- *(replay-ui)* Keep replay hydration off the UI thread and out of a panic
- *(wowsunpack)* Stop discarding crew skills on some builds
- *(replay-ui)* Count a legacy dump as available game data
- *(data-mgr)* Make the download sequencing test actually detect concurrency
- *(replay-ui)* Treat a build already proved unloadable as unavailable
- *(replay-ui)* Report a directory download from the moment it starts
- *(cli)* Move console_writer before tests, drop owned-path comparisons
- *(cli)* Show a message box when a parse error has no console to write to
- *(cli)* Normalize finalize-update paths before comparison
- *(cli)* Return the normalized path finalize-update deletes
- *(armor)* Convert fuse travel at the ship-model scale, not BigWorld
- *(data)* Read dumped builds through BuildCas, not a raw vfs/ tree
- *(ballistics)* Arm the fuse against effective armor, not nominal
- *(armor-viewer)* Re-resolve the camo selection after a mid-decode reload
- *(theme)* Make text_dim actually dimmer than body text
- *(theme)* Scope DIM_CONTRAST_FLOOR to test builds
- *(armor-viewer)* Make engaged mode toggles visible
- *(ui)* Repair review findings from the colour-pass wave
- *(ui)* Twitch token button reads validation_failed, not is_valid
- *(settings)* Stop wows-dir focus gate from going stale off-tab
- *(search)* Order Map's nullary op check before the catalogue special-case
- *(search)* Add doc comment and strengthen free-text test
- *(search)* Union alt labels, make | a real or, pin not precedence
- *(search)* Cut inside a quantifier body and tighten sugar spans
- *(search)* Double interior quotes and finish deriving the quoting rule
- *(config/query-ast)* Descend into Not in Expr::children
- *(config/query-text)* Only split a term on a standalone nullary operator
- *(config/query-sql)* Make the map catalogue half answer its operator
- *(replay-ui)* Colour the timeline-failure message from the semantic layer
- *(query-bar)* Thread locale into pill numbers, reuse the outcome key, cover roster composition
- *(query-bar)* Canonicalise collapses a single-child root uniformly
- *(query-bar)* Pin Quant bracket span coverage, rename at_row_start
- *(query-bar)* Type suggestion category, discriminating tier test
- *(query-bar)* Paint nested group frames outermost first
- *(query-bar)* Review round -- fragment rewriting, focus, and depth tint
- *(query-bar)* Make the focus repair survive the frame, rank the fragment
- *(query-bar)* Carry nesting on the bracket stroke, drop the fill
- *(query-bar)* Drop the dead-code allows and offer match-level fields
- *(search)* Balance the reply count and drop stale value replies
- *(search)* Let query-bar edits address a one-pill query
- *(search)* Repaint for catalogue value rows and drop superseded replies
- *(search)* Harden the query bar's per-keystroke paths
- *(search)* Name old ships from the index and repair missing PR
- *(search)* Make a stored rating survive a re-index, prefer the provider
- *(theme)* Merge the active dock tab into its page
- *(theme)* Quiet the settings attention tab
- *(renderer)* Eliminate zoom/pan input lag and correct the lock comment
- *(renderer)* Restore first-frame collab logs and honor cancel mid-burst
- *(renderer)* Restore doc comments and add frame/clock alignment test
- *(renderer)* Key preview bake slot ownership by id, not row
- *(preview)* Serialize build loads, restart the loop, and bound the map textures
- *(query-bar)* Pin literal strings and gate pill_text as test-only
- *(query-bar)* Pin enum-value round trip, label equality, and exhaustive label match
- *(query-bar)* Pin roster coverage, the nullary invariant, and the no-op trap in set_field
- *(query-bar)* Fix set_field's contract wording and widen exhaustive seeding
- *(query-bar)* Square the segment click-target floor to row height
- *(query-bar)* Dedicated separator colour and hover-wash review fixes
- *(query-bar)* Keep the keyboard off rows the pointer cannot click
- *(query-bar)* Sweep every roster shape through the segment resolvers
- *(query-bar)* Open the value editor whenever the value is replaced
- *(query-bar)* Keep the dropdown at bar width and the caret hit test on its own row
- *(core)* Untypo the standart game-mode token, sharpen the id-table test
- *(battle-world)* Widen game_mode_id's unknown to carry its true u32 value
- *(search)* Exclude the unrepresentable game mode, narrow its value, fix labels, pin translations
- *(search)* Typeset game-mode constant-name labels for reading, not shouting
- *(search)* A typed date means that whole local day
- *(search)* Real-database date-inequality and fall-back-DST test coverage
- *(query-bar)* Withdraw a minted placeholder when its editor is dismissed
- *(query-bar)* Report the restore a segment click performs
- *(query-bar)* Gate the click retry on identity, not on a restore having happened
- *(query-bar)* Edit a term where its pill is, and refuse a withdrawn pill's path
- *(query-bar)* Keep an in-place caret inside the bar and in the pill's slot
- *(query-bar)* Size the suggestion popup to its content, not the bar
- *(search)* Refresh the game-mode gap on re-index; log unrecognised ids
- *(query-bar)* Keep a typed minted value, wire the box's neighbours, mark the box
- *(query-bar)* Frame the open box, cover the pill it sits in, scope the fill claim
- *(query-bar)* Let dropdown popup width follow content, not the anchor
- *(search)* Route the mode alias to game-mode, not game-type
- *(query-bar)* Vertically centre the inline edit box's text
- *(replays)* Make ship config dump match closer to in-game description + fix for old versions
- *(search)* Move map preview to its own icon, fix backwards sort arrows
- *(search)* Tint outcomes the way the file listing does
- *(search)* Pad the results table, and trim its column lines to the header
- *(query-bar)* Backspace removes the filter at the caret in one press
- *(renderer)* Keep the replay renderer dark under the light theme
- *(query-bar)* Backspace reaches the filters inside a quantifier
- *(search)* Pad the results table, and stop the clip eating its dividers
- *(query-bar)* Stop quoting text values inside the value editor box
- *(search)* The render action is a play button, not a film strip
- *(render)* Report a failed startup instead of exiting with no window
- *(player_tracker)* Use CBOR for API calls
- *(toolkit)* Stop a stats outage from draining the request budget
- *(player-tracker)* Key live-match writes to the match they started for
- *(toolkit)* Require completed ShipBuilds uploads
- *(toolkit)* Reject redirected ShipBuilds uploads
- *(toolkit)* Validate debug ShipBuilds responses
- *(toolkit)* Preflight ShipBuilds payloads
- *(toolkit)* Harden ShipBuilds replay batches
- *(toolkit)* Count only the game's own replays towards session stats
- *(wows-replays)* Review fixes for the game-data context
- Review fixes for the game-data untangle
- Unbreak the parity test build and a clippy lint in test targets
- Close review gaps in the egui_inbox wake paths
- *(toolkit)* Drop the unread ship_id field from the armor viewer catalog
- *(toolkit)* Clear remaining clippy -D warnings lints
- *(toolkit)* Parse workspace root shorthand from the string so drive and UNC prefixes shorten identically on every platform
- *(toolkit)* Skip kittest snapshot comparison when no wgpu adapter exists
- *(toolkit)* Skip flush retries when a replay file no longer exists
- *(toolkit)* Read the live roster from the battle in progress

### ⚡ Performance

- *(gpui-port)* Remove per-frame UI-thread work in replay inspector render paths
- *(player-tracker)* Precompute historical row expansion factors
- *(player-tracker)* Hoist the sort boundary and decorate the in-range count
- *(player-tracker)* Split the clan cache so only a real input change queries
- *(replay-ui)* Virtualize the ungrouped listing and collapse large groupings
- *(replays)* Remember which builds could not be resolved
- *(replay-ui)* Remember when a build has no fire-section geometry
- *(replays)* Pin the main build and bound the rest with an LRU
- *(replay-ui)* List replays from the index without parsing them
- *(replays)* Add a profiling harness for the replay load path
- *(replays)* Cut per-packet hashing and repeated skill case conversion
- *(wowsunpack)* Build the VFS index without copying it three times
- *(replays)* Cache converted GameParams for dumped builds
- *(data-mgr)* Share one HTTP client across game data requests
- *(data-mgr)* Download a build selection sequentially into the shared CAS
- *(armor-viewer)* Composite camos in the shader instead of on the CPU
- *(armor-viewer)* Decode each camo image once and share bind groups
- *(armor-viewer)* Decode camos on a worker thread
- *(armor-viewer)* Decode camos on one worker per pane
- *(wows-replays)* Zero-copy metadata APIs and streaming interleaved Blowfish decrypt
- *(wows-toolkit)* Scan replay directories via metadata-only parsing
- *(wows-replays)* Stop paying for diagnostics and arg growth per packet
- Cut per-packet dispatch and allocation costs in replay processing
- *(wows-toolkit)* Use the borrowed metadata parse for bulk directory scans
- *(wows-toolkit)* Read directory-scan headers on one worker per core

### ◀️ Revert

- *(core)* Replay world units are 15 meters after all

## [0.1.70] - 2026-06-29

### 🚀 Features

- *(wowsunpack)* Expose unit ucType + game-params min CBOR output
- *(wows-data-mgr)* Add CasVfs read-only filesystem over manifest + CAS
- *(wows-data-mgr)* Add BuildCas resolver with legacy fallback and conservative symlink pruning
- *(wows-data-mgr)* Stop materializing symlink trees on download
- *(wows-toolkit)* Load dumped builds through CasVfs instead of symlink tree
- *(wows-toolkit)* Borrow GUI assets from dumped builds via CasVfs
- *(wowsunpack)* Describable trait, return types, gap-safe modifier rendering
- *(wowsunpack)* Describable for Modernization
- *(wowsunpack)* Describable for Exterior; DRY translate_exterior core
- *(wowsunpack)* Describable for CrewSkill
- *(wowsunpack)* Describable name+description for Unit and Ability
- *(wowsunpack)* Delegating Describable for Param
- *(wowsunpack)* Retain raw consumable effect field map on AbilityCategory
- *(wowsunpack)* Per-flavor consumable effect modifiers via AbilityCategory
- *(wowsunpack)* Ttx unit constants and recovered BigWorld scales
- *(wowsunpack)* Ttx ShipStats model and stat newtypes
- *(wowsunpack)* Ttx ModifierBundle aggregation
- *(wowsunpack)* Extract typed TTX hull/engine base stats at parse time
- *(wowsunpack)* Ttx durability and mobility factories
- *(wowsunpack)* Ttx torpedo-protection and submarine battery stats
- *(wowsunpack)* Ttx armor min/max stat
- *(wowsunpack)* Retain torpedo fields (speed/damage/visibility) on Projectile
- *(wowsunpack)* Extract torpedo launcher base stats at parse time
- *(wowsunpack)* Ttx torpedo factory (damage/speed/range/visibility/reload)
- *(wowsunpack)* Extract artillery gun/component base stats at parse time
- *(wowsunpack)* Recover BigWorld dispersion constants and dispersion formula
- *(wowsunpack)* Shell projectile fields and weapon-type damage/burn tables
- *(wowsunpack)* Ttx main-battery artillery factory
- *(wowsunpack)* Ttx secondary-battery (ATBA) factory
- *(wowsunpack)* Extract fire-control maxDistCoef at parse time
- *(wowsunpack)* Extract visibility base fields; transcribe FactoryVisibility
- *(wowsunpack)* Ttx visibility (concealment) factory
- *(wowsunpack)* Ttx ship_stats orchestration entry point
- *(wowsunpack)* Ttx stat label sourcing from global.mo
- *(wowsunpack)* ATBA-specific stat labels for secondaries
- *(wowsunpack)* Effective consumable stats with modifiers applied; ModifierBundle::apply
- *(wowsunpack)* Surface per-type consumable effect fields (smoke/fighters/regen) with modifiers
- *(wows-core)* Add Version::base_eq (friendly-only equality); matches reuses it
- *(wowsunpack)* Display on stat newtypes; StatValue + ShipStats::rows() enumeration
- *(wowsunpack)* Map shell muzzle speed (MetersPerSecond) and submarine battery into ShipStats::rows()
- *(wows-replays)* Nested property-path update decoding + TUPLE arg support
- *(wowsunpack)* Add TranslationKey newtype for IDS_* catalog keys
- *(wowsunpack)* Typed dispersion ellipse API (horizontal + vertical semi-axes)
- *(wowsunpack)* Parse gun dispersion-curve fields + dispersion_curve() builder
- *(wowsunpack)* Surface vertical dispersion as a TTX stat
- *(wowsunpack)* Loadout-level artillery_dispersion profile (ellipse at any range)
- *(wowsunpack)* TTX stat render + diff layer (StatLine/StatDelta)
- *(wowsunpack)* Per-module ShipStats enumeration (module_options)
- *(wowsunpack)* Always-valid TTX stat labels (humanized field_key fallback)
- *(wowsunpack)* Effects engine types (Loadout/Effects/EffectsState/EffectiveModifiers)
- *(wowsunpack)* Enumerate a loadout's effects (skills/triggers/consumables)
- *(wowsunpack)* Resolve effects to a modifier bundle (+ adrenaline formula)
- *(wowsunpack)* Apply adrenaline reload + spotter range via EffectiveModifiers::stats
- *(wowsunpack)* Parse damageValue/countToModifier/interpolators; bump cache to 12
- *(wowsunpack)* Parse ship innate skills (HP-breakpoint adrenaline)
- *(wowsunpack)* Add Stacks activation + stacking effect kinds
- *(wowsunpack)* Enumerate stacking triggers (Furious + potential-damage)
- *(wowsunpack)* Resolve stacking effects into the modifier bundle
- *(wowsunpack)* Clamped piecewise-linear Interpolator::eval + max_x
- *(wowsunpack)* Expose modifier_identity (per-name fold identity)
- *(wowsunpack)* Heat activation/kind + enumerate atbaHeat
- *(wowsunpack)* Resolve heat effects (lerp identity->configured by ratio)
- *(wowsunpack)* InnateAdrenaline kind + enumerate ship innate skills
- *(wowsunpack)* Resolve innate adrenaline (clamp/lerp HP breakpoints)
- *(wowsunpack)* CrewSkillLogicTrigger consumable_type/duration accessors
- *(wowsunpack)* Typed TriggerCondition on binary effects
- *(wowsunpack)* SituationFacts + TriggerCondition::holds
- *(wowsunpack)* Effects::situation_state derives state from SituationFacts
- *(wowsunpack)* Split main-gun and secondary range detection into distinct visibility slots
- *(wowsunpack)* Add TTX stat-attribution provenance data model
- *(wowsunpack)* Add ModifierSources side-channel and zero-cost Recorder
- *(wowsunpack)* Tag modifier sources per upgrade/skill in Effects::resolve
- *(wowsunpack)* Record durability/mobility/battery stat provenance
- *(wowsunpack)* Record armor stat provenance (hull module base)
- *(wowsunpack)* Record main-battery artillery and shell provenance
- *(wowsunpack)* Record secondary-battery provenance
- *(wowsunpack)* Record torpedo armament provenance
- *(wowsunpack)* Record visibility provenance
- *(wowsunpack)* Add ship_stats_explained and provenance coverage/replay tests
- *(wowsunpack)* Add TTX attribution render layer
- *(wowsunpack)* Add SecondaryBattery/SecondaryMount types and secondary grouping helpers
- *(wowsunpack)* Model secondaries as per-caliber sub-batteries
- *(wowsunpack)* Add StatKey and derived_from upstream links to attribution
- *(wowsunpack)* Link derived stats (rotation time, on-fire/range detection) to upstream
- *(wowsunpack)* Attribute spotter and adrenaline-reload coefficients to their input
- *(wowsunpack)* Surface derived_from in render and guard every changed stat is explained
- *(wowsunpack)* Attribute shell damage and fire chance to real inputs (decompose net factors)
- *(wowsunpack)* Add consumable TtxStat variants, ConsumableCard, and rows
- *(wowsunpack)* Effective_consumable reports applied modifiers for attribution
- *(wowsunpack)* Enumerate and attribute ship consumables in orchestration
- *(wowsunpack)* Per-input stat contribution deltas, isolated values, and waterfall
- *(wowsunpack)* Surface raw delta and running value on ContributorLine
- *(wowsunpack)* Link dispersion provenance to max range
- *(wowsunpack)* Surface inherited contributors from derived_from upstream stats
- *(wows-toolkit)* Enable the AV1 video export codec

### 🐛 Bug Fixes

- *(wowsunpack)* Import game_params_to_pickle without vfs gate; bump to 0.36.1
- *(wowsunpack)* Surface per-species modifiers without ship context as Unresolved
- *(wowsunpack)* Include tacticalParams in consumable effect field map
- *(wowsunpack)* Merge logic.modifiers into consumable effect fields
- *(wowsunpack)* Render -1 consumable counts as infinity label via modifier translations
- *(wowsunpack)* Guard ttx modifier classification for absent-additive names and accessor mismatch
- *(wowsunpack)* Use real GTRotationSpeed modifier name for torpedo traverse
- *(wowsunpack)* Parse shell timeFactor; document artillery deferrals
- *(wowsunpack)* Match weapon hardpoints nation-agnostically
- *(wowsunpack)* Bump cache FORMAT_VERSION for TTX schema; strip divider/arrow in types
- *(wowsunpack)* Warn on dropped TTX ammo rows; drop guessed species default
- *(wowsunpack)* Restore CrewPersonality/Crew getters dropped before 0.37.0
- *(wowsunpack)* Fail-open modifier gating to latest; classify returns Result instead of defaulting to multiply
- *(wows-core)* Normalize Account.def stripped versions to replay-header friendly form
- *(wows-core)* Gate friendly_from_account_def_parts behind parsing feature
- *(wowsunpack)* Classify 6 captain-skill modifier table gaps
- *(wowsunpack)* Handle pickled Value::Weak in cbor/json converters
- *(replays)* Entity spec sort order bug with nullable/dynamic sized payloads
- *(wowsunpack)* Treat USER_TYPE as variable-size for exposed-method ordering
- *(wowsunpack)* Tolerate absent crew-skill LogicTrigger fields
- *(wowsunpack)* Dedup duplicate client methods to match engine exposed-method ids
- *(wowsunpack)* Resolve <=0.11.x SHIP_CONFIG fixed-dict shape
- *(wowsunpack)* Record secondary shells under Secondary* TtxStat variants
- *(wowsunpack)* Drop inert visibilityFactor/visibilityFactorByPlane reads
- *(wowsunpack)* Document consumable version assumption, species fallback, and warn on charge-kind mismatch
- *(replay-renderer)* Make any ship right-clickable and keep its context menu open
- *(minimap-renderer)* Drop zero-byte encoder packets when muxing
- *(minimap-renderer)* Default single replays to the stats panel

### ⚡ Performance

- *(wowsunpack)* Intern VFS volume filenames to cut ~382K allocations
- *(wowsunpack)* Shrink VFS directory child lists after dedup
- *(wows-toolkit)* Build the file-browser file list lazily
- *(wows-toolkit)* Memory-map CJK/Thai fallback fonts instead of reading them
- *(wowsunpack)* Cut GameParams parse peak ~52% via pickled sorted-Vec Dict

## [0.1.69] - 2026-06-11

### 🚀 Features

- Add support for WASM compilation
- *(wows-data-mgr)* New command for updating derived assets, gc, and add compressed gameparams + english translations
- *(replays)* Merge multiple per-player replays into a single rendered view
- *(toolkit)* Propagate merged perspectives through the live replay renderer
- *(data-mgr)* Backfill constants.json via refresh-derived; auto-gc
- *(insights)* Add wows-replay-insights crate for build resolution
- *(replays)* Consumable inventory tracking + team roster panels
- *(replays)* Merged-replay roster polish, zoom decoupling, default tweaks
- *(renderer)* Multi-codec video stack (gpu-video, rav1e AV1, muxide)
- *(replays)* Seed Vehicle entities from onArenaStateReceived
- *(replays)* Consumables/heals in skills expansion, disconnect highlight, terse perspective label
- *(renderer)* Expose bitrate config; default to ~10 MiB file-size target
- *(data)* Download old-version game data on demand
- *(data)* Check for and update cached game data
- *(wowsunpack)* Add `pkgs` command to resolve paths to required .pkg files
- *(data-mgr)* Audit dump VFS coverage, hard-fail incomplete dumps
- *(scripts)* Minimal cross-depot download in bulk_archive
- *(wowsunpack)* Typed, version-aware GUI asset resolver
- *(data-mgr)* Add verify, migrate-cas, and update commands
- *(data-mgr)* Complete-build to add maps without re-downloading basecontent
- *(bulk_archive)* Download via steamroom daemon to cut rate limiting
- *(wowsunpack,toolkit)* Version-aware consumable id resolution
- *(wowsunpack)* Extend consumable id layouts back to 0.7.0
- *(toolkit)* Show the equipped module loadout in the build panel
- *(toolkit)* Borrow current-build class icons for pre-12.0 replays
- *(wgcheck)* Add WGCheck .gch report parser
- *(toolkit)* Validate the game data cache against the remote repository
- *(renderer)* Skip pre-battle by default and fix old-replay assets/ranges
- *(battle-world)* Scaffold crate with bevy_ecs
- *(battle-world)* Ingest option types
- *(battle-world)* Entity components
- *(battle-world)* Resources and entity index
- *(battle-world)* World lifecycle and analyzer skeleton
- *(battle-world)* Entity lifecycle and position ingestion with parity tests
- *(battle-world)* Vehicle property and aim ingestion with parity tests
- *(battle-world)* Kills, damage, and self-stat ingestion with parity tests
- *(battle-world)* Player construction and chat ingestion with parity tests
- *(battle-world)* Consumable ingestion with parity tests
- *(battle-world)* Plane and ward ingestion with parity tests
- *(battle-world)* Projectile and shot-hit ingestion with parity tests
- *(battle-world)* Capture point, score, zone, and smoke ingestion with parity tests
- *(battle-world)* Match state and finalization ingestion with parity tests
- *(battle-world)* Score-card battle report with parity tests
- *(battle-world)* ECS-native read API with cached query states
- *(minimap-renderer)* Read battle state from BattleView (ECS-native)
- *(battle-world)* Port MergedReplays to wrap BattleWorld
- *(typedefs)* Preserve def semantic type names via ArgType::Named
- *(typedefs)* Collect semantic names across the type tree
- *(wowsunpack)* Def-name to newtype registry
- *(replayshark)* Audit-types subcommand for def newtype coverage
- *(packet2)* Non-fatal payload leftover diagnostics with semantic name
- *(error)* Attach def semantic name to RpcValueParseFailed
- *(minimap)* Dead-reckon visible ship positions during playback
- *(skills)* Generated modern captain skill grid table
- *(renderer)* Show full captain skill grid in build popover
- *(skill-grid)* Add pre-rework grids and unified skill_grid API
- *(wows-core)* Add NormalizedPos::lerp
- *(battle-world)* Position timeline types and merge helper
- *(battle-world)* Scan_replay driver and ScanCollector trait
- *(battle-world)* MetadataCollector for self-team, duration, battle-start
- *(battle-world)* PositionTimelineCollector (world + minimap samples)
- *(minimap)* Interpolate ship positions from shared timeline; retire dead-reckon
- *(minimap)* Per-frame render clock in advance_clock for smooth export
- *(toolkit)* Install shared position timeline in export and playback
- *(minimap)* Rename TurretDirection to CameraDirection and origin it from the ship icon position
- *(battle-world)* World-aware scan_replay_world driver and WorldScanCollector trait
- *(minimap)* Add shared ammo_type_color helper keyed on AmmoType
- *(minimap)* Add ShotTracerTip draw command and render
- *(minimap)* Emit ammo-colored tip per main-battery shot
- *(renderer)* Plumb battle_end clock into shared renderer state
- *(renderer)* Draw match start/end ticks on the playback timeline
- *(constants)* Resolve constants build via repo manifest by friendly version
- *(constants)* Fetch version-matched constants for cross-region replays
- *(minimap)* Scale tracer length by caliber, size tip to line width, fade timeline ticks
- *(core)* Add GunId/GunBits newtypes with bitmask expansion
- *(decode)* Decode shootOnClient/shootATBAGuns into WeaponFired payload
- *(merge)* Treat secondary fire methods as cross-perspective
- *(params)* Collect secondary battery ammo names from atba mounts
- *(params)* Add secondary_ammo_param resolver
- *(battle-world)* Add SecondaryShotState component and order resource
- *(ingest)* Record secondary shots from secondary fire events
- *(view)* Expose active_secondary_shots
- *(renderer)* Draw secondary battery dots from shooter to target
- *(params)* Extract per-gun secondary ammo ordered by hardpoint
- *(secondary)* Pace dots by per-gun shell via firing GunId
- *(params)* Add CrewSkillType newtype, bump cache format to 5
- *(params)* Add SkillPointCost newtype for captain skill tiers
- *(params)* Add CrewSkillName newtype for skill string identity
- *(skills)* Recognize IFHE/Dazzle by name, fix stale IFA id
- *(assets)* Add CrewSkill GuiAsset and crew_skill_icon_slug
- *(params)* Extract shared build_skill_grid for skill layout
- *(data)* Add lazy crew-skill icon cache
- *(replays)* Inspector build carries full captain skill grid
- *(replays)* Render captain skill grid with icons in inspector
- *(params)* Parse modernization slots + applicability; slot-count
- *(data)* Add modernization + signal icon caches; fix mod icon path
- *(replays)* Inspector build carries upgrade slots + signals
- *(replays)* Render upgrade slots + signals as icons in inspector
- *(replays)* Dedup abilities into consumables fallback
- *(wowsunpack)* Read per-ship camera orbit trajectories
- *(wowsunpack)* Expose camera trajectories on ship config
- *(armor-viewer)* Camera orbit ellipse geometry builder
- *(armor-viewer)* Hold camera trajectories and ellipse UI state
- *(armor-viewer)* Upload camera orbit ellipse overlay
- *(armor-viewer)* Camera orbit checkbox and mode selector
- *(viewport)* Camera animation and orthographic view presets
- *(viewport)* Navigation gizmo geometry and hit-test
- *(viewport)* Navigation gizmo draw, interact, and Viewport3D API
- *(armor-viewer)* Show navigation gizmo over the 3D viewport
- *(params)* Codegen version-gated modifier settings table
- *(params)* Format modifiers into description fragments
- *(params)* Port common skill modifier value transforms
- *(replays)* Generate captain skill descriptions from modifiers
- *(params)* Expand KnownCrewSkill to full catalog; fix IFA mapping
- *(replays)* Generate upgrade/signal descriptions from modifiers
- *(armor-viewer)* Toggleable ship-center marker overlay
- *(wowsunpack)* Camera trajectory carries inner/outer states + resolve(fov,height)
- *(armor-viewer)* FOV + camera-height knobs with inner/outer envelope
- *(armor-viewer)* Camera-rings section, slider resets, reorder ship-center
- *(armor-viewer)* Move camera-rings group to the bottom of display settings
- *(renderer)* Add EncoderWorker background encode thread
- *(renderer)* Drive VideoEncoder through the async EncoderWorker
- *(minimap-renderer)* Shared panel math helpers for stats/roster
- *(minimap-renderer)* Load_ribbon_icons for stats-panel ribbons
- *(minimap-renderer)* Ribbon icon keys, healable HP, stable ribbon order
- *(renderer)* Plumb ribbon/subribbon icons to desktop + video backends
- *(collab)* Transport ribbon/subribbon icons to web clients
- *(renderer)* Compact stats header + white healable silhouette meter
- *(renderer)* Wrapping ribbon icon grid in stats panel
- *(renderer)* Team-roster top HP bar with current/max text
- *(replays)* Decode and render modern-replay ribbons
- *(armor)* Inner/outer camera orbit rings with per-ring hover
- *(minimap)* Dim secondary fire and shell tips, retire ATBA dot path
- *(ui)* Rework replay inspector stats and add open-data-dir button
- *(armor)* Sidebar common settings popover and synced display overlays
- *(wgpu)* Widen backends and bias DX12 on Windows
- *(renderer)* Heal-state + regenerationHealth-based healable pool
- *(renderer)* Pixmap heal-state coloring + charcoal silhouette
- *(collab-egui)* Heal-state coloring + charcoal silhouette
- *(renderer)* Per-consumable availability with reload cooldown
- *(battle-world)* Add Division component with in-game labels
- *(gameparams)* Extract Repair Party heal rate into AbilityCategory
- *(insights)* Carry modifier-applied Repair Party heal rate to ConsumableInventory
- *(renderer)* Split healable region into per-charge and remaining pool
- Obfuscate Discord invite with ROT13
- *(armor)* Add zoom-path spoke mesh builder
- *(armor)* Add zoom-path toggle fields to ArmorPane
- *(armor)* Upload zoom-path spokes in the camera overlay
- *(armor)* Add zoom-path toggle UI and strings
- *(viewport)* Add ArcballCamera::set_eye_and_target
- *(armor)* Add camera_perspective geometry module
- *(armor)* Add perspective state, enter/exit, and sync
- *(armor)* Drive viewport camera from perspective lock
- *(armor)* Add camera perspective UI controls and strings
- *(armor)* Add water-aim geometry for perspective camera
- *(armor)* Aim perspective camera at the water plane
- *(armor)* Add perspective projection mode and far-side clamp
- *(armor)* Add water aim-point marker mesh builder
- *(armor)* Track perspective aim marker and sync look mode
- *(armor)* Perspective aim marker, projection selector, rings-independent toggle
- *(viewport_3d)* Add LightingSettings value type with presets
- *(armor)* Store lighting and detach flag on pane and defaults
- *(viewport_3d)* Half-Lambert hull lighting via per-mesh lit flag
- *(armor)* Light hull meshes and feed pane lighting to the viewport
- *(armor)* Hull lighting controls and presets in display settings
- *(armor)* Detach display settings into a floating egui window
- *(armor)* Persist hull lighting in armor viewer defaults
- *(armor)* Relabel directional slider as Light intensity

### 🐛 Bug Fixes

- Wowsunpack extract permission denied on Linux/macOS (#35)
- Use DirectX as default rendering backend instead of vulkan
- Updates to symlinking / version detection for CAS
- Update replayshark / replay parser to use updated manifest format
- *(replays)* Parsing of legacy packets now uses correct legacy packet mapping
- *(minimap-renderer)* Use full-precision world positions for smooth ship motion
- *(minimap-renderer)* Wrap detected-teammate outline fully around ship tips
- *(toolkit)* Move alt-perspective load button into the replay's own action row
- *(toolkit)* Thread the tab's Replay Arc into build_replay_view; clear stale cancel signal on every step start
- *(toolkit)* Coalesce slider-drag Seeks and skip frame publish on cancelled steps
- *(replays)* Suppress enemy spotted outline in single-replay sessions
- *(ui)* Species name fallback + drop redundant scroll wrappers
- *(wowsunpack)* Parse pre-rework GameParams without dropping params
- *(scripts)* Download per-build translation catalogs for the dump
- *(scripts)* Get translations from the client depot, not localization depot
- *(scripts)* Tolerate nix "Git tree is dirty" warnings in tool output
- *(wowsunpack)* Reject out-of-bounds pkg ranges instead of panicking
- *(wows-replays)* Parse old replays; tolerate sparse arena state, fail fast on missing roster
- *(bulk_archive)* Tolerate dirty-tree nix warning in pkg resolution
- *(bulk_archive)* Host Steam token auth + retry transient download failures
- *(bulk_archive)* Use atomic downloads and tolerate cold nix start
- *(bulk_archive)* Survive unicode errors, drop delta-removal, bind daemon account
- *(replay)* Use team color when a replay has no clanColor
- *(replay)* Only bridge versioned constants forward to newer builds
- *(wows-replays)* Map full player FixedDict for pre-0.10.7 replays
- *(wows-replays)* Complete player_key_map for 0.10.7-0.12.7
- *(wowsunpack)* Tolerate truncated ship-config blobs from older clients
- *(wows-replays)* Decode pre-rework captain skills (0.9.x bitmask)
- *(minimap-renderer)* Fall back to a system font when the game has no TTF
- *(bulk_archive)* Fetch translations from the localization depot (552994)
- *(toolkit)* Don't panic on malformed achievement result entries
- *(wows-replays)* Correct old-replay battle-state decoding
- *(toolkit)* Render old replays with fallback assets and correct builds
- *(wowsunpack)* Read consumable detection ranges from the category root for old clients
- *(wowsunpack)* Gate game_assets on the vfs feature for wasm
- *(wows-replays)* Resolve chat/voiceline sender names across versions
- *(renderer)* Keep chat overlay inside the minimap
- *(wows-replays)* Correct packet decoding flagged by game-script audit
- *(battle-world)* Address M1 ECS review (plane/ward indices, reset inventory preservation, dead ships, shot-tracking default, entity lifetime)
- *(battle-world)* Load test game data from dumped build archives with per-build caching
- *(battle-world)* Model weapon type as enum and track selected ammo per weapon type
- *(battle-world)* Close M2 parity gaps (arena health, spawned players, chat fallback) and remove buff-zone sentinel
- *(battle-world)* Close M3 parity gaps (cap-point index gaps, weather ordering, connection info)
- *(battle-world)* Resolve captain at entity-create time for report parity
- Make explicit maxHealth updates authoritative over the highest-health fallback
- *(nested-prop)* Peel ArgType::Named before structural match
- *(packet2)* Drop false-positive method leftover diagnostic; wire property diagnostics to replayshark
- *(game-params)* Make changePriorityTargetPenalty optional
- *(minimap)* Pace shell tracers by server time-to-impact
- *(renderer)* Borrow fonts from dump builds newest-first
- *(playback)* Drive playback at display rate, not snapshot rate
- *(renderer)* Load pre-rework crew skill icons from big/small subdirs
- *(renderer)* Load crew skill icons from the replay's own build
- *(minimap)* Per-variant position tracks so in-AOI motion lerps instead of snapping
- *(minimap)* Pace shell tracers by learned per-salvo impact time
- *(minimap)* Install learned salvo flight times in export, playback, and CLI
- *(minimap)* Color salvos/torpedoes by owner relation, skip unknown instead of defaulting to enemy
- *(decode)* Fall through to EntityMethod on malformed secondary fire args
- *(params)* Pick secondary ammo deterministically for mixed-caliber ships
- *(armor-viewer)* Waterline at model Y=0, drop dockYOffset shift
- *(armor-viewer)* Inline camera mode selector to keep popover open
- *(replays)* Restore SVG ship-class + ribbon icons (revert roster icons off PNG texture cache)
- *(viewport)* Mark viewport dirty and mirror on gizmo and animation camera changes
- *(viewport)* Foreshorten gizmo axis arms instead of normalizing
- *(params)* Tag modifiers with unresolved values as label-only
- *(params)* Modifier number sign follows the delta, not the value type
- *(params)* Triggered skills use trigger modifiers + trigger-type sentence
- *(armor-viewer)* Clamp navigation gizmo to the visible viewport
- *(replays)* Load entity specs on the extracted-dir path and resolve EntityCreate bounds safely
- *(minimap-renderer)* Group BULGE after main-caliber cluster in ribbon order
- *(renderer)* Char-safe ribbon label truncation; trim const doc
- *(net)* Honor the OS trust store for HTTPS instead of bundled roots
- *(net)* Add HTTP timeouts, retries, and root-cause logging
- *(net)* Validate wows-numbers data before caching it
- *(net)* Build the GitHub client inside the network runtime
- *(replays)* Populate regenerationHealth from entity props
- *(render)* Prefer Vulkan over DX12 on Windows
- *(renderer)* Hold heal per-charge target fixed while healing
- *(armor)* Drop unused extern crate in camera_perspective
- *(armor)* Refresh perspective saved camera on ship reload
- *(armor)* Flip normal on back faces to remove double-sided hull lighting seam
- *(armor)* Fade directional hull lighting with transparency to hide see-through seam
- Add description to wows-battle-world

### ⚡ Performance

- *(replays)* Load replays off the UI thread
- *(replays)* Resolve skill-grid icons in two passes
- *(replays)* Cache decoded icon textures per build
- *(renderer)* Tile rav1e AV1 encoding for multi-core parallelism
- *(renderer)* AV1 speed preset 8 + 16-way tiling for ~30s render
- *(collab)* Replace 100ms session-event poll with egui_inbox
- *(armor)* Decouple lighting changes from mesh re-upload; add fading light-source marker
- *(settings)* Cache game-data cache-dir stats instead of walking every frame

### ◀️ Revert

- *(scripts)* Drop fix_gui_holes.py -- nearest-build copy was unsound

## [0.1.68] - 2026-04-09

### 🚀 Features

- Add content-addressed storage deduplication + better metadata tracking for dumped builds

### 🐛 Bug Fixes

- Another stab at fixing memory consumption

## [0.1.67] - 2026-04-08

### 🐛 Bug Fixes

- Bump pickled dep to reduce RAM usage when converting GameParams

## [0.1.66] - 2026-04-07

### 🚀 Features

- Persist armor thickness legend position/collapse state

### 🐛 Bug Fixes

- Windows would change size actively

## [0.1.65] - 2026-04-07

### 🚀 Features

- Minimap renderer now respects chat/kill feed enable/disable options
- Add `max_duration`, `played_duration`, and `extra_duration` fields to exported match metadata
- Add MSI installer to releases
- Add batch replay export
- Add --recreate-game-params arg to minimap renderer CLI to recreate the cache if the internal format changes
- Add application setting to enable persisting data required for old replay compatibility

### 🐛 Bug Fixes

- *(wowsunpack)* Update to pickled 2.0-alpha4 to fix bugs surfaced in WoWs v15.3 + delete flaky tests
- Window sizes would shrink/grow after restarting the app when a non-1.0 scaling factor was applied
- Wows-data-mgr now exports the `gui/ships_silhouettes` directory so that CLI renderers can render the HP bar silhouette
- Rendered videos did not appropriately display CJK text
- Updating the application language will update any parsed replays' text
- Protocol tests were failing

## [0.1.64] - 2026-03-20

### 🚀 Features

- *(minimap-renderer)* Added option to dump all frames
- Allow test ships to be seen in armor viewer

### 🐛 Bug Fixes

- App defaults for updates/log files were incorrect
- I think I FINALLY fixed settings not saving for some people
- File > Check for Updates now does not respect the main app setting for checking for updates on startup

## [0.1.63] - 2026-03-17

### 🐛 Bug Fixes

- Some settings weren't being properly persisted (#30)

## [0.1.62] - 2026-03-15

### 🐛 Bug Fixes

- UI scaling was not being persisted

## [0.1.61] - 2026-03-14

### 🐛 Bug Fixes

- Main app window position was not being restored on startup
- Completely remove logic involving bundled constants data, except for using it as a fallback

## [0.1.60] - 2026-03-14

### 🐛 Bug Fixes

- Settings were not properly persisted on change
- Constants fallback sometimes was unreliable, which might break constants data updates

## [0.1.58] - 2026-03-08

### 🚀 Features

- Multi-language support

## [0.1.57] - 2026-03-05

### 🚀 Features

- Add replay sessions for group replay reviews
- Add tactics board
- Add tactics web page

### 🐛 Bug Fixes

- Ensure native windows do not depend on each other for repainting

## [0.1.55] - 2026-03-02

### 🚀 Features

- Add utility function for parsing game version from its data + update tests

## [0.1.54] - 2026-02-26

### 🐛 Bug Fixes

- Refactoring from wows-replays
- Ribbon icons were not properly loading

## [0.1.53] - 2026-02-25

### 🚀 Features

- Rudimentary realtime armor viewer
- Add hull upgrades to armor viewer

### 🐛 Bug Fixes

- Refactor child window repainting for perf / accuracy
- Come very close to real turret positions -- TODO rework

## [0.1.50] - 2026-02-18

### 🚀 Features

- Sign the toolkit binary

### 🐛 Bug Fixes

- Make it so searching doesn't make all nodes expanded when not searching

## [0.1.49] - 2026-02-18

### 🐛 Bug Fixes

- Armor viewer nation list was not scrollable + broke armor viewer

## [0.1.48] - 2026-02-18

### 🚀 Features

- Armor viewer
- *(armor)* Fix turret transform + sync options across panes
- *(armor)* Allow clicking to select armor regions, right-click to disable
- *(armor)* Show stacked plates

### 🐛 Bug Fixes

- Refactor to use Vfs
- Operations now load
- Game params are not reloaded when loading ShipAssets

## [0.1.47] - 2026-02-16

### 🚀 Features

- Add buttons for opening replays in game
- Holding ALT on with expanded replay details will show inverse damage dealt details (fixes #24)
- Show confirmation dialogs for destructive or annoying actions
- *(renderer)* Use fonts from game and fix scaling + show torpedo ranegs

### 🐛 Bug Fixes

- Improve error message visibility in UI
- Refactor updating WoWs game dir to ensure state is properly cleaned up
- Ensure that unsupported game versions surface errors
- *(renderer)* Make overlapping ship config labels rotate around their circle to avoid collisions

## [0.1.47-beta2] - 2026-02-16

### 🚀 Features

- Add progress callback for video export + ensure we can set prefer_cpu
- *(renderer)* Refactor how ship range filters applied

### 🐛 Bug Fixes

- Refactor networking logic to occur in background thread and re-enable logging

## [0.1.47-beta1] - 2026-02-14

### 🚀 Features

- *(renderer)* Add disable ship ranges button
- *(renderer)* Add chat overlay + enhance window title
- Show warning when GPU renderer cannot be used and fallback to CPU renderer

### 🐛 Bug Fixes

- *(renderer)* Fix smooth scrolling
- *(renderer)* Fix ghost trails
- Attempt to handle constants data updates better + surface errors better
- Update bundled constants data
- Mitigate against GPU mem leak when app is minimized

## [0.1.47-alpha6] - 2026-02-14

### 🚀 Features

- *(renderer)* Add speed trails, improved score bar, and kill feed
- *(renderer)* Add keyboard shortcuts and make the UI a bit prettier
- *(renderer)* Add options for disabling end-of-battle text + buff counters

## [0.1.47-alpha5] - 2026-02-13

### 🐛 Bug Fixes

- Performance improvements + hopefully fix deadlock causing app to crash

## [0.1.47-alpha4] - 2026-02-13

### 🚀 Features

- Check for constants file updates when loading replays
- *(renderer)* Add event timeline
- Add cap capture events
- Support multiple versions of the game, so long as they are installed

### 🐛 Bug Fixes

- Players that were never spotted now show on the replay results

## [0.1.47-alpha2] - 2026-02-11

### 🚀 Features

- *(renderer)* Add right-click option + options for showing/hiding dead ship info

### 🐛 Bug Fixes

- If the app state cannot be deserialized, reset it

## [0.1.47-alpha1] - 2026-02-11

### 🚀 Features

- Add achievement icons
- Add option to limit session stats

## [0.1.46] - 2026-02-06

### 🚀 Features

- Show player ribbons when row is expanded

### 🐛 Bug Fixes

- Cumulative -> average
- Maybe fix icon not working in CI builds?

## [0.1.45] - 2026-02-05

### 🚀 Features

- Add charts to session stats
- Allow taking screenshots of charts

## [0.1.44] - 2026-01-30

### 🚀 Features

- Switch graphics renderer from glow to wgpu
- Add manual secondaries

### 🐛 Bug Fixes

- Restore the stream sniper tech
- Remove plain bomb from damage to prevent double-counting
- Refactoring to fix clippy lints
- Auto-updater should write the new exe in same directory as old exe
- Incomplete match results warning was broken
- Some session stats weren't been shown. hopefully finally fixed?

## [0.1.43] - 2026-01-28

### 🚀 Features

- Add ability to update session stats from multiple selected items in replay list
- Show players who disconnect early from battle
- Show warning when replay has incomplete results
- Add error text when the toolkit fails to check for updates

### 🐛 Bug Fixes

- Tomato.gg no longer supports WoWs
- Newly parsed replays did not correctly sort by PR
- Bump wows_replays version to hopefully fix never-spotted players not being listed in score
- Re-parse replay on modification
- PR colors match WoWs-Numbers (thanks janatan)

## [0.1.42] - 2026-01-21

### 🚀 Features

- Add ship name to interaction player name hover text
- Add PR calculation (thanks WoWs Numbers)
- Reverse the damage interaction details to show ship name normally and player name on hover

### 🐛 Bug Fixes

- Auto-updater had a bug in how it renamed files
- Replay details no longer cause crash in matches with bots
- Only show achievements header when player has achievements

## [0.1.41] - 2026-01-21

### 🚀 Features

- Rudimentary session stats

### 🐛 Bug Fixes

- Restore replay view's context menus for grouped items
- Remove air support bomb to prevent damage double-counting

## [0.1.40] - 2026-01-20

### 🚀 Features

- Add replay grouping by ship/date + show win/loss

### 🐛 Bug Fixes

- Rework error propagation for better error info and app resiliance during updates

## [0.1.39] - 2026-01-20

### 🚀 Features

- Add damage breakdowns by player
- Add damage dealt/received breakdowns to tooltip and expanded info
- Add damage interactions to exported data

### 🐛 Bug Fixes

- Update embedded contants file

## [0.1.32] - 2025-03-27

### 🐛 Bug Fixes

- Application icon is now embedded in binary/shows when pinned to taskbar

## [0.1.31] - 2025-03-18

### 🚀 Features

- *(replays)* Allow exporting as CSV

## [0.1.30] - 2025-03-17

### 🚀 Features

- *(replays)* Test ship players can see their own stats

### 🐛 Bug Fixes

- *(replays)* Replay export filename replaces all characters which may bug filename

## [0.1.30-alpha2] - 2025-03-17

### 🚀 Features

- *(replays)* Add data export
- *(replays)* Add data auto-export in settings tab
- *(replays)* Data export provides module and skill names
- *(replays)* Show build info when player details are expanded

### 🐛 Bug Fixes

- *(replays)* Only make one attempt to parse historical replays
- *(replays)* Fix inconsistencies between auto data export and manual export

## [0.1.29] - 2025-03-05

### 🐛 Bug Fixes

- *(replays)* Constants data was not being loaded from disk

## [0.1.28] - 2025-03-05

### 🚀 Features

- *(replays)* Add fires/floods/cits/crits
- *(replays)* Add icons for IFA/Dazzle builds
- *(replays)* Add damage received and distance traveled
- *(replays)* Move column filters to replay tab
- *(replays)* Support file drag and drop
- Refactor tables
- *(replays)* Allow double clicking a table row to expand it
- *(replays)* Improvements to the player listing table
- *(replays)* Add skill info hover text to expanded row
- Show data collection consent window

### 🐛 Bug Fixes

- *(replays)* Decode HTML entities in chat messages
- *(replays)* Fix broken potential damage breakdown
- *(replays)* Refactor background replay parsing logic to prevent possible panics
- *(replays)* Fix hover labels for received damage
- *(replays)* Fixed long damage hover text
- *(replays)* Get rid of hardcoded stats indices

## [0.1.27] - 2024-11-24

### 🚀 Features

- Update prompt window renders markdown
- *(replays)* Implement sortable columns in replay viewer
- Expose player on GameMessage
- *(replays)* Player clan is now shown with chat message

### 🐛 Bug Fixes

- Map.bin was being written to disk by the replay parser lib by accident
- Adjustments to stream sniper detection
- *(player_tracker)* Fix filtering by player name

## [0.1.26] - 2024-11-20

### 🚀 Features

- Expose clan color and make your own div gold

### 🐛 Bug Fixes

- *(replays)* Fix stream sniper detection in replay parser
- Default settings were not properly applied

## [0.1.25] - 2024-11-17

### 🚀 Features

- *(player_tracker)* Only consider ranked / random battles
- Add twitch integration to detect stream snipers
- *(player_tracker)* Ignore players in division
- *(player_tracker)* Add more time ranges for time filter
- *(player_tracker)* Add players from current match with stream sniper detection
- *(settings)* Allow customizing which twitch channel to watch for player tracker

### 🐛 Bug Fixes

- Bug with loading game data when no locale is set

## [0.1.24] - 2024-11-15

### 🚀 Features

- *(player_tracker)* Add editable player notes

### 🐛 Bug Fixes

- *(player_tracker)* Fix bug with sorting encounters in time range
- *(player_tracker)* Colors stopped for high numbers
- Dark mode did not work for system-wide light mode users

## [0.1.23] - 2024-11-15

### 🚀 Features

- *(replays)* Add base xp
- *(replays)* Add checkbox to auto-load most recent replay
- *(replays)* Colorize base XP and damage
- Add new player tracker tab
- *(replays)* Add hover text to break down damage by damage type

### 🐛 Bug Fixes

- *(replays)* Fixed total damage numbers reflecting incorrect teams
- *(replays)* Fix operation replays failing to load

## [0.1.21] - 2024-11-12

### 🚀 Features

- *(replays)* Show which division a player was in (div letters probably don't match in-game)
- Default wows dir was previously broken, now should work

### 🐛 Bug Fixes

- Resolved application hang when first using the application

## [0.1.20] - 2024-11-11

### 🚀 Features

- *(replays)* Add total damage dealt in a match between the teams
- *(replays)* Selected replay will be highlighted in sidebar
- *(replays)* Add indicator for if a player disconnected from match
- *(replays)* Add action button to see raw player metadata

### 🐛 Bug Fixes

- Log file rotates hourly to reduce total log file size
- *(replays)* Airstrike and plane potential damage are the same

## [0.1.19] - 2024-11-10

### 🚀 Features

- Show actual damage numbers
- Add button for showing raw battle results
- Add potential and spotting damage + fixed some labels

## [0.1.18] - 2024-09-14

### 🚀 Features

- *(replays)* Add more statuses to indicate some action was done

### 🐛 Bug Fixes

- *(replays)* Fix bug where app would crash if it was focused at the end of a match
- *(settings)* Setting WoWs directory didn't work so well
- *(replays)* Chat is visually more appealing, easier to read (fixes #3)
- *(app)* Only show update window if there's a build to download

## [0.1.17] - 2024-09-05

### 🐛 Bug Fixes

- *(replays)* Watch replays directory only

## [0.1.16] - 2024-09-05

### 🚀 Features

- *(file_unpacker)* Add support for serializing as JSON/CBOR, including for WoWs Toolkit's internal representation
- Game version updates are auto-detected and new files will be auto-loaded
- *(replays)* Add support for ranked and sending ranked builds back to ShipBuild
- *(replays)* Consolidate the manual replay loading into a single button

## [0.1.15] - 2024-09-03

### 🚀 Features

- *(replays)* Add button for exporting game chat
- *(replays)* Add support for sending replays that were created when app was closed

### 🐛 Bug Fixes

- *(settings)* Sending replay data was not enabled by default
- Log files were not cleared
- *(replays)* Fix ci compilation error

## [0.1.13] - 2024-08-30

### 🐛 Bug Fixes

- *(replays)* Replays would not show any data when parsing

## [0.1.12] - 2024-08-30

### 🚀 Features

- *(resource_unpacker)* Add button for dumping GameParams.json
- Automatically send builds to ShipBuilds.com

## [0.1.10] - 2024-04-02

### 🐛 Bug Fixes

- *(replays)* Fix incompatability with 13.2.0

## [0.1.9] - 2024-03-11

### 🐛 Bug Fixes

- *(replays)* Replays in build-specific dirs should now work

## [0.1.8] - 2024-03-10

### 🚀 Features

- Add support for tomato.gg

### 🐛 Bug Fixes

- *(replays)* Double processing of replays
- Ensure replays dir is correctly reset if wows dir changes
- Improve perf for file listing filter + regression from egui update
- Ensure the found replays dir is used for loading replay files

## [0.1.0] - 2024-01-03
