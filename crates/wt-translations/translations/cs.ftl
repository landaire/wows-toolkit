# You are encouraged to suggest edits to this file on GitHub by either filing
# an issue, editing the file directly and creating a pull request, or just
# mentioning it in the Discord.
## meta
meta-language_name = Čeština

## dialog
dialog-continue_in_english = Pokračovat v angličtině
dialog-continue_in_language = Pokračovat v češtině
dialog-select_language = Vybrat jazyk
dialog-machine_translation_warning = Většina překladů byla strojově vygenerována a může být nepřesná.

## ui.tabs
ui-tabs-unpacker = Rozbalovač zdrojů
ui-tabs-settings = Nastavení
ui-tabs-replay_parser = Inspektor záznamů
ui-tabs-player_tracker = Sledování hráčů
ui-tabs-armor_viewer = Prohlížeč pancíře
ui-tabs-model_viewer = Prohlížeč modelů
ui-tabs-stats = Statistiky
ui-tabs-directory_stats = Statistiky { $dir }
ui-tabs-close_directory_stats = Zavřít statistiky adresáře
ui-tabs-search_stats = Statistiky: { $query }
ui-tabs-close_search_stats = Zavřít statistiky hledání
ui-tabs-search = Hledání
ui-tabs-search_these_replays_unavailable = Tyto záznamy zatím nebyly indexovány
ui-tabs-zoom_in_panel = Přiblížit
ui-tabs-zoom_out_panel = Oddálit
ui-tabs-close_panel = Zavřít
ui-tabs-close_tab = Zavřít
ui-tabs-close_other_tabs = Zavřít ostatní
ui-tabs-close_tabs_to_the_right = Zavřít vpravo

## ui.buttons
ui-buttons-yes = Ano
ui-buttons-no = Ne
ui-buttons-send_replays = Odesílat záznamy
ui-buttons-send_build_data = Odesílat jen data buildů
ui-buttons-send_nothing = Neodesílat nic
ui-buttons-switch_to_replays = Přepnout na záznamy
ui-buttons-keep_current = Ponechat současné nastavení
ui-buttons-stop = Zastavit
ui-buttons-copy = Kopírovat
ui-buttons-cancel = Zrušit
ui-buttons-continue_ = Pokračovat
ui-buttons-install_update = Nainstalovat aktualizaci
ui-buttons-view_release = Zobrazit vydání
ui-buttons-clear_settings = Vymazat nastavení
ui-buttons-more_options = Více možností
ui-buttons-create_issue = Vytvořit hlášení
ui-buttons-discord = Discord
ui-buttons-github = GitHub
ui-buttons-view_github = Zobrazit projekt na GitHub
ui-buttons-choose = Vybrat...
ui-buttons-reset = Obnovit
ui-buttons-clear = Vymazat
ui-buttons-select_all = Vybrat vše
ui-buttons-download = Stáhnout
ui-buttons-retry = Zkusit znovu

## ui.menu
ui-menu-file = Soubor
ui-menu-check_updates = Zkontrolovat aktualizace
ui-menu-about = O aplikaci
ui-menu-quit = Ukončit

## ui.windows
ui-windows-build_consent = Souhlas se sběrem buildů
ui-windows-replay_migration = Přechod na sdílení záznamů
ui-windows-crash_detected = Zjištěno zhroucení aplikace
ui-windows-update_available = Dostupná aktualizace
ui-windows-network_warning = Síťové upozornění
ui-windows-download_game_data = Stáhnout herní data
ui-windows-error = Chyba
ui-windows-software_encode = Žádný GPU kodér videa
ui-windows-about = O aplikaci
ui-windows-tactics_board = Taktická tabule
ui-windows-minimize = Minimalizovat
ui-windows-maximize = Maximalizovat
ui-windows-restore = Obnovit
ui-windows-close = Zavřít

## ui.dialogs
ui-dialogs-build_consent_message = Chcete odesílat informace o buildech hráčů z hodnocených a náhodných bitev vývojáři? Tento sběr dat pomáhá komunitě hromadně analyzovat buildy hráčů. Kdykoli se můžete odhlásit v nastavení.
ui-dialogs-replay_migration_message = Toolkit nyní umí sdílet celé záznamy, což umožňuje mnohem podrobnější analýzu zápasů než samotná data buildů. Bitvy, ve kterých hrajete testovací loď, se nesdílejí. Chcete přejít na sdílení surových záznamů?
ui-dialogs-crash_message = Vypadá to, že WoWs Toolkit se při posledním spuštění zhroutil. Pokud chcete tento problém nahlásit, vytvořte prosím hlášení na GitHub nebo se připojte na server Discord a poskytněte níže uvedené informace.
ui-dialogs-crash_clear_settings = Pokud by za problém mohla být zodpovědná data uložená aplikací, můžete zkusit vymazat nastavení stisknutím tlačítka níže. Tím se vymažou všechna nastavení. Sledovaní hráči zůstanou zachováni. Vaše záznamy a data WoWs budou v bezpečí.
ui-dialogs-update_message = Je dostupná verze { $tag } WoWs Toolkit
ui-dialogs-update_notes = Poznámky k vydání
ui-dialogs-update_asset_pending = Stažení pro Windows zatím není k dispozici. Stav sestavení zjistíte na stránce vydání.
ui-dialogs-update_windows_only = Aktualizace dostupná, ale momentálně je podporován pouze Windows.
ui-dialogs-p2p_warning = Spolupracující relace používají P2P síť. Ostatní uživatelé v relaci mohou vidět vaši IP adresu.
ui-dialogs-software_encode_message = Nebyl nalezen žádný podporovaný GPU kodér videa, proto bude tento export kódován softwarově. To je mnohem pomalejší a dlouhá bitva může trvat několik minut.
ui-dialogs-download_game_data_intro = Některé záznamy potřebují herní data, která nejsou nainstalována. Vyberte buildy ke stažení.
ui-dialogs-download_build_row = Verze { $version } (build { $build })
ui-dialogs-download_replays_needing = potřebné pro { $count ->
    [one] { $count } záznam
    [few] { $count } záznamy
   *[other] { $count } záznamů
}
ui-dialogs-download_availability_exact = publikováno
ui-dialogs-download_availability_nearest = žádná přesná shoda, nejbližší je { $version } (build { $build })
ui-dialogs-download_availability_unpublished = nikdy nepublikováno
ui-dialogs-download_availability_unreachable = publikováno, ale nepodařilo se načíst seznam souborů
ui-dialogs-download_plan_pending = Zjišťuje se, co je potřeba stáhnout...
ui-dialogs-download_objects_to_fetch = Objekty ke stažení pro zaškrtnuté buildy: { $count }
ui-dialogs-download_plan_failed = Nepodařilo se zjistit, co je potřeba stáhnout
ui-dialogs-download_plan_no_cache_dir = Není nastaven adresář mezipaměti herních dat. Vyberte jej v Nastavení a zkuste to znovu.
ui-dialogs-file_dialog_failed = Dialog pro výběr souboru nelze otevřít: { $reason }

## ui.labels
ui-labels-error_occurred = Došlo k chybě:
ui-labels-made_by = Vytvořil landaire.
ui-labels-credits = Díky Trackpad, TTaro, lkolbly za jejich příspěvky.
ui-labels-pr_credits = Údaje a vzorec pro výpočet osobního hodnocení (PR) poskytuje WoWs Numbers.
ui-labels-suppress_warning = Příště nezobrazovat
ui-labels-more_info = Více informací
ui-labels-app_version = Verze { $version }
ui-labels-project_license = WoWs Toolkit je distribuován pod licencí { $license }.
ui-labels-third_party_notices = Upozornění třetích stran
ui-labels-notices_search_hint = Hledat v upozorněních
ui-labels-no_matching_notices = Hledání neodpovídá žádné upozornění.

## ui.messages
ui-messages-bug_report_info_copied = Informace pro hlášení chyby byly zkopírovány.
ui-messages-update_downloading = Stahování aktualizace: { $read } z { $total }
ui-messages-update_downloading_unknown = Stahování aktualizace: zatím { $read }
ui-messages-app_up_to_date = Aplikace je aktuální
ui-messages-checking_app_updates = Kontrola aktualizací aplikace...
ui-messages-update_starting = Stahování aktualizace...
ui-messages-update_check_failed = Kontrola aktualizací selhala
ui-messages-game_data_loaded = Herní data úspěšně načtena
ui-messages-no_replays_detected = Nebyly zjištěny žádné záznamy. Je váš adresář WoWs správně nastaven?
ui-messages-game_data_builds_downloaded = Stažena herní data pro { $count ->
    [one] { $count } build
    [few] { $count } buildy
   *[other] { $count } buildů
}
ui-messages-game_data_download_failed = Nepodařilo se stáhnout herní data
ui-messages-game_data_up_to_date = Herní data jsou aktuální
ui-messages-game_data_updates_available = { $count ->
    [one] { $count } uložený build má k dispozici novější data
    [few] { $count } uložené buildy mají k dispozici novější data
   *[other] { $count } uložených buildů má k dispozici novější data
}
ui-messages-game_data_cache_valid = Mezipaměť herních dat je v pořádku a odpovídá vzdálenému repozitáři
ui-messages-game_data_cache_invalid = { $count ->
    [one] { $count } uložený build je zastaralý nebo poškozený
    [few] { $count } uložené buildy jsou zastaralé nebo poškozené
   *[other] { $count } uložených buildů je zastaralých nebo poškozených
}
ui-messages-replay_load_failed = Nepodařilo se načíst záznam
ui-messages-twitch_token_invalid = Token Twitch je neplatný nebo vypršel. Aktualizujte ho v Nastavení.
ui-messages-wows_dir_invalid = Adresář World of Warships není platný. Zkontrolujte cestu v Nastavení.
ui-messages-graphics_fallback = Při minulém spuštění se okno nevykreslilo, proto se nyní vykresluje na procesoru. Může být pomalejší.
ui-messages-graphics_fallback_retry = Příště použít grafickou kartu
ui-messages-replay_spam_protection = Odpojeno: hostitel otevírá záznamy příliš rychle
ui-messages-wows_dir_not_set = Adresář World of Warships není nastaven
ui-messages-constants_version_mismatch =
    Verze souboru mapování dat záznamu neodpovídá verzi hry.
    Výsledky po bitvě nemusí být přesné. Vyčkejte prosím, než správci projektu aktualizují mapování na serveru.
ui-messages-session_started = Relace zahájena
ui-messages-user_joined = { $name } se připojil(a)
ui-messages-user_timeout = { $name } — časový limit vypršel
ui-messages-user_left = { $name } odešel/odešla
ui-messages-session_ended = Relace ukončena
ui-messages-session_error = Chyba relace: { $msg }
ui-messages-connected_to_session = Připojeno k relaci
ui-messages-host_opened_replay = Hostitel otevřel záznam: { $name }
ui-messages-host_closed_replay = Hostitel zavřel záznam
ui-messages-session_rejected = Relace odmítnuta: { $reason }
ui-messages-drop_not_a_replay = Toto není soubor záznamu
ui-messages-drop_not_replays = Toto nejsou soubory záznamů
ui-messages-drop_skipped = { $count ->
    [one] Přeskočen { $count } přetažený soubor, který není záznamem ani složkou
    [few] Přeskočeny { $count } přetažené soubory, které nejsou záznamy ani složkami
   *[other] Přeskočeno { $count } přetažených souborů, které nejsou záznamy ani složkami
}
ui-messages-log_copied = Zkopírováno { $bytes } KB ze souboru { $file } do schránky
ui-messages-log_copy_failed = Nepodařilo se přečíst soubor protokolu: { $error }
ui-messages-log_not_found = V adresáři { $dir } nebyl nalezen žádný soubor protokolu

## stat
stat-damage = Poškození
stat-spotting_damage = Poškození z pozorování
stat-frags = Zabití
stat-raw_xp = Hrubé XP
stat-base_xp = Základní XP
stat-win_rate = Míra výher
stat-personal_rating = Osobní hodnocení
stat-match_contribution = Přínos v bitvě
stat-capture_points = Body za obsazení
stat-planes_shot_down = Sestřelená letadla
stat-anti_air_damage = Protiletadlové poškození
stat-survival_rate = Míra přežití
stat-torpedoes_spotted = Odhalená torpéda
stat-avg_pr = Prům. PR
stat-avg_prefix = Prům. { $name }
stat-net_credits = Čisté kredity
stat-gross_credits = Získané kredity
stat-battle_cost = Cena bitvy
stat-base_credits = Základní kredity
stat-ship_xp = XP lodi
stat-free_xp = Volné XP
stat-commander_xp = XP velitele

## chart
chart-combined = Kombinované
chart-combined_suffix = (Kombinované)
chart-rolling_average_suffix = (Klouzavý průměr)

## confirm
confirm-open_in_game = Tím se spustí World of Warships. Pokračovat?
confirm-clear_all_session_stats = Tím se vymažou všechny statistiky relace. Pokračovat?
confirm-set_as_session_stats = Tím se nahradí vaše aktuální statistiky relace. Pokračovat?

## error
error-file_watcher_creation = Nepodařilo se vytvořit sledování souborů: { $error }
error-replay_dir_watch = Nepodařilo se sledovat adresář záznamů: { $error }

## ui.settings.app
ui-settings-app-check_for_updates = Kontrolovat aktualizace při spuštění
ui-settings-app-enable_logging = Povolit logování (projeví se po restartu)
ui-settings-app-enable_logging_tooltip = Zapisovat ladicí logy do souboru v adresáři dat aplikace. Užitečné při řešení problémů.
ui-settings-app-data_sharing_mode = Sdílení dat (hodnocené a náhodné bitvy)
ui-settings-app-open_data_dir_tooltip = Otevře složku dat aplikace (nastavení, logy, data v mezipaměti) ve správci souborů.
ui-settings-app-proxy_url = HTTP proxy
ui-settings-app-proxy_url_hint_live = host:port, nebo ponechte prázdné pro použití systémového nastavení proxy
ui-settings-app-theme = Motiv
ui-settings-app-theme_system = Systémový
ui-settings-app-theme_dark = Tmavý
ui-settings-app-theme_light = Světlý
ui-settings-app-code_integrity = Blokovat nepodepsaný kód (projeví se po restartu)
ui-settings-app-code_integrity_tooltip = Odmítá načítat kód, který nepodepsal Microsoft, čímž se do této aplikace nedostanou překryvy, nahrávací nástroje a zvukové utility. Ty jsou častou příčinou pádů a zamrznutí při vykreslování. Grafické ovladače jsou podepsané přes Windows a fungují dál. Po spuštění relace už to nelze vypnout, takže se změna projeví až při dalším spuštění. Volba Automaticky ochranu vynechá, pokud máte nainstalovanou metodu zadávání textu od třetí strany, kterou by jinak zablokovala. Ostatní ochrany zůstávají zapnuté bez ohledu na toto nastavení; všechny vypnete spuštěním s --no-hardening.
ui-settings-app-code_integrity_automatic = Automaticky
ui-settings-app-code_integrity_always = Vždy
ui-settings-app-code_integrity_never = Nikdy
ui-settings-app-language = Jazyk

## ui.settings.wows
ui-settings-wows-description = Cesta k instalaci World of Warships
ui-settings-wows-directory_hint = Adresář World of Warships
ui-settings-wows-browse = Procházet...

## ui.settings.wows.cache
ui-settings-wows-cache-heading = Mezipaměť herních dat
ui-settings-wows-cache-description = Vyexportovaná herní data, aby šlo otevřít i záznamy ze starších buildů
ui-settings-wows-cache-auto_dump = Ukládat herní data pro kompatibilitu starších záznamů
ui-settings-wows-cache-browse = Procházet
ui-settings-wows-cache-open_folder = Otevřít složku
ui-settings-wows-cache-delete_old = Smazat starší verze
ui-settings-wows-cache-stats = Mezipaměť herních dat: { $size } v { $count ->
    [one] { $count } verzi
    [few] { $count } verzích
   *[other] { $count } verzích
}
ui-settings-wows-cache-check_updates = Zkontrolovat aktualizace
ui-settings-wows-cache-actions = Akce mezipaměti
ui-settings-wows-cache-actions_tooltip = Zkontrolovat aktualizace nebo ověřit uložené buildy
ui-settings-wows-cache-update_all = Aktualizovat vše
ui-settings-wows-cache-updates_available = { $count ->
    [one] { $count } uložený build má k dispozici novější data
    [few] { $count } uložené buildy mají k dispozici novější data
   *[other] { $count } uložených buildů má k dispozici novější data
}
ui-settings-wows-cache-validate = Ověřit mezipaměť
ui-settings-wows-cache-repair = Opravit
ui-settings-wows-cache-repair_needed = { $count ->
    [one] { $count } uložený build je zastaralý nebo poškozený
    [few] { $count } uložené buildy jsou zastaralé nebo poškozené
   *[other] { $count } uložených buildů je zastaralých nebo poškozených
}

## ui.settings.replay
ui-settings-replay-column_visibility_description = Vyberte, které sloupce hráčů se zobrazí v tabulce výsledků záznamu. Můžete také kliknout pravým tlačítkem na libovolné záhlaví sloupce.
ui-settings-replay-show_damage_dealt_bar = Zobrazit pruh způsobeného poškození
ui-settings-replay-show_damage_received_bar = Zobrazit pruh přijatého poškození
ui-settings-replay-show_nation_flags = Zobrazit vlajky národů
ui-settings-replay-enable_previews = Zobrazit náhled minimapy při najetí
ui-settings-replay-enable_previews_tooltip = Najetí na záznam jej na pozadí načte a přehraje, aby vznikl opakující se náhled minimapy. Na pomalých discích toto vypněte.
ui-settings-replay-auto_export_data = Automatický export dat
ui-settings-replay-export_path_hint = Adresář automatického exportu dat
ui-settings-replay-export_path_missing = Adresář neexistuje. Data do něj nelze exportovat.
ui-settings-replay-index_all_replays = Indexovat všechny záznamy
ui-settings-replay-current_path = Aktuální cesta k záznamům
ui-settings-replay-hide_test_ship_stats = Skrýt statistiky testovacích lodí v seznamu záznamů
ui-settings-replay-hide_test_ship_stats_description = Seznam záznamů zobrazuje NDA místo hodnot z bitev odehraných na testovacích lodích
ui-settings-replay-grouping_description = Seskupit seznam záznamů podle data, podle lodi, nebo vůbec
ui-settings-replay-row_elements_description = Které podrobnosti zobrazuje každý řádek seznamu záznamů

## ui.settings.stats
ui-settings-stats-session_scope_description = Které bitvy statistiky relace počítají: ty, které odehrajete a přidáte ručně, nebo každou bitvu od spuštění aplikace
ui-settings-stats-card_sections = Sekce karty statistik
ui-settings-stats-card_sections_description = Které sekce karta statistik zobrazuje a obsahuje její obrázek

## ui.settings.renderer
ui-settings-renderer-suppress_software_encode = Nezobrazovat varování o softwarovém kódování
ui-settings-renderer-suppress_software_encode_description = Spustit export videa bez předchozího varování, že nebyl nalezen žádný GPU kodér videa
ui-settings-renderer-layers = Výchozí zobrazení
ui-settings-renderer-layers_description = Co zobrazí nové okno přehrávače. Tyto hodnoty zapisuje i tlačítko Uložit jako výchozí v přehrávači.
ui-settings-renderer-own_ship_ranges = Dosahy vlastní lodi
ui-settings-renderer-own_ship_ranges_description = Kruhy dosahů, se kterými se otevře loď nahrávajícího hráče
ui-settings-renderer-export_timing_description = Přizpůsobit exportované video délce, nebo přehrát bitvu určitou rychlostí
ui-settings-renderer-codec_description = Kodek videa, kterým se export kóduje. Automaticky vybere nejlepší, který tento počítač dokáže použít.

## ui.settings.tracker
ui-settings-tracker-view_mode = Zobrazení aktuálního zápasu
ui-settings-tracker-view_mode_description = Kolik informací o každém hráči zobrazuje sestava aktuálního zápasu
ui-settings-tracker-win_rate_mode = Hodnoty aktuálního zápasu
ui-settings-tracker-win_rate_mode_description = Zda hodnoty v sestavě pokrývají celý účet každého hráče, nebo jen loď, na které pluje

## ui.settings.unpacker
ui-settings-unpacker-output_dir = Výstupní adresář extrakce
ui-settings-unpacker-output_dir_description = Kam Rozbalovač zdrojů zapisuje extrahované soubory

## ui.settings.session
ui-settings-session-display_name = Zobrazované jméno
ui-settings-session-suppress_ip_warning = Nezobrazovat upozornění na IP adresu P2P
ui-settings-session-ip_warning_tooltip = Spolupracující relace používají P2P síť. Ostatní uživatelé v relaci mohou vidět vaši IP adresu.
ui-settings-session-disable_auto_open = Zakázat automatické otevírání oken relace
ui-settings-session-auto_open_tooltip = Když je povoleno, okna relace (záznamy, taktické tabule) se nebudou otevírat automaticky. Stále je můžete otevřít z nabídky relace.

## ui.settings.twitch
ui-settings-twitch-get_token = Získat přihlašovací token
ui-settings-twitch-get_token_tooltip = Používáme přihlašovací stránku Chatterino, protože poskytuje token s potřebnými oprávněními (v podstatě token moderátora s oprávněními chatu) a odstraňuje potřebu, aby vývojář WoWs Toolkit hostoval vlastní přihlašovací stránku, která by měla stejný výsledek.
ui-settings-twitch-paste_token_no_token = Vložit token (žádný token nenastaven)
ui-settings-twitch-paste_token_tooltip = Načte přihlašovací údaj ze schránky
ui-settings-twitch-paste_token_valid = Vložit token (token platný)
ui-settings-twitch-paste_token_unvalidated = Ověřování tokenu
ui-settings-twitch-paste_token_invalid = Vložit token (token neplatný / vypršel)
ui-settings-twitch-paste_token_unavailable = Vložit token (nelze ověřit)
ui-settings-twitch-monitored_channel = Sledovaný kanál (výchozí vlastní)
ui-settings-twitch-channel_not_found = Twitch nemá kanál s názvem { $channel }. Místo něj se sleduje váš vlastní kanál.
ui-settings-twitch-not_moderator = Přihlášený účet není moderátorem tohoto kanálu, takže jeho chat nelze číst.
ui-settings-twitch-signed_in_as = Přihlášen jako { $who }

## ui.replay
ui-replay-copy_bug_report_info = Kopírovat informace pro hlášení chyby
ui-replay-match_age = před { $age }
ui-replay-listing_caption = Záznamy
ui-replay-loading_game_data_version = Načítání herních dat pro { $version }...
ui-replay-spectator = Divák
ui-replay-loading = Načítání...
ui-replay-preview_loading = Vytváření náhledu...
ui-replay-preview_no_game_data = Žádná herní data pro verzi klienta { $value }
ui-replay-preview_unreadable_because = Tento záznam se nepodařilo načíst: { $value }
ui-replay-preview_unwalkable = Bitvu z tohoto záznamu nelze zpracovat: { $value }
ui-replay-preview_unknown_version = Tento záznam uvádí nečitelnou verzi klienta: { $value }
ui-replay-preview_no_map = Žádná data mapy pro { $value }
ui-replay-preview_render_failed = Náhled nelze vykreslit: { $value }
ui-replay-preview_panicked = Náhled se zastavil kvůli vnitřní chybě: { $value }
ui-replay-incomplete_results = Neúplné výsledky zápasu
ui-replay-incomplete_results_tooltip = Záznam zatím nemá výsledky z konce zápasu. Data budou automaticky znovu načtena po skončení zápasu a přidání výsledků.
ui-replay-no_chat = V tomto záznamu nebyly odeslány žádné chatové zprávy
ui-replay-chat_copy_all = Kopírovat vše
ui-replay-chat_save_to_file = Uložit do souboru
ui-replay-chat_save_title = Uložit herní chat
ui-replay-export_results_title = Exportovat výsledky
ui-replay-export_chat_save = Chat: uložit do souboru
ui-replay-export_chat_copy = Chat: kopírovat
ui-replay-results_exported = Výsledky exportovány
ui-replay-results-victory = Vítězství
ui-replay-results-defeat = Porážka
ui-replay-results-draw = Remíza
ui-replay-chat_saved = Chat uložen do { $path }
ui-replay-chat_save_failed = Chat nebyl uložen: { $error }
ui-replay-team_damage = Týmové poškození:{" "}
ui-replay-team_share = { $pct } z celkové hodnoty týmu ({ $team })
ui-replay-economics-premium = Prémiový účet
ui-replay-economics-premium_none = Žádný
ui-replay-economics-premium_wargaming = Wargaming Premium
ui-replay-economics-premium_warships = Warships Premium
ui-replay-economics-base_credits = Základní kredity
ui-replay-economics-battle_credits = S prémiovým účtem
ui-replay-economics-bonuses = Bonusy
ui-replay-economics-compensation = Kompenzace
ui-replay-economics-penalty = Pokuta
ui-replay-economics-gross_credits = Získané kredity
ui-replay-economics-service = Údržba
ui-replay-economics-resupply = Munice a spotřební materiál
ui-replay-economics-camouflage = Maskování
ui-replay-economics-signals = Signální vlajky
ui-replay-economics-economic_bonuses = Ekonomické bonusy
ui-replay-economics-doubloons = Utracené dublony
ui-replay-economics-battle_cost = Cena bitvy
ui-replay-economics-net_credits = Čisté kredity
ui-replay-economics-base_xp = Základní XP
ui-replay-economics-ship_xp = XP lodi
ui-replay-economics-free_xp = Volné XP
ui-replay-economics-commander_xp = XP velitele
ui-replay-hide_my_stats = Skrýt statistiky mých testovacích lodí
ui-replay-open_manually = Ručně otevřít soubor záznamu...
ui-replay-open_directory = Otevřít adresář záznamů...
ui-replay-search_these_replays = Prohledat tyto záznamy
ui-replay-import_constants = Importovat soubor constants.json...
ui-replay-contributing = Odesílání příspěvku: { $done } z { $total ->
    [one] { $total } záznamu
    [few] { $total } záznamů
   *[other] { $total } záznamů
}
ui-replay-contributed = Odesláno { $sent } z { $total ->
    [one] { $total } záznamu
    [few] { $total } záznamů
   *[other] { $total } záznamů
}
ui-replay-contribute_nothing_shared = Nejprve v Nastavení zvolte, co chcete sdílet
ui-replay-contribute_none_listed = Nejsou uvedeny žádné záznamy k odeslání
ui-replay-contribute_not_ready = Záznamy lze odeslat, až se načtou herní data a nastavení
ui-replay-contribute_already_running = Odesílání již probíhá
ui-replay-auto_export_failed = Bitvu se nepodařilo zapsat: { $error }
ui-replay-auto_exported = Bitva byla exportována do { $file }
ui-replay-opened_new_battle = Otevřena nová bitva: { $battle }
ui-replay-new_battle_listed = Nová bitva: { $battle }
ui-replay-results_arrived = Výsledky bitvy { $battle } dorazily
ui-replay-constants_written = { $count ->
    [one] Mapování výsledků pro { $count } build bylo staženo
    [few] Mapování výsledků pro { $count } buildy byla stažena
   *[other] Mapování výsledků pro { $count } buildů byla stažena
}
ui-replay-constants_import_title = Importovat constants.json
ui-replay-constants_imported = Mapování výsledků pro build { $build } bylo importováno
ui-replay-constants_import_failed = Mapování nebylo importováno: { $reason }
ui-replay-constants_no_build = Nejprve načtěte build hry
ui-replay-constants_latest_written = Nejnovější mapování výsledků bylo staženo
ui-replay-constants_check_failed = Mapování výsledků nelze zkontrolovat: { $reason }
ui-replay-constants_build_label = build { $build }
ui-replay-constants_generating = Aktualizace herních konstant pro { $version }...
ui-replay-constants_generated = Herní konstanty pro { $version } byly vygenerovány za { $seconds } s
ui-replay-constants_generation_failed = Herní konstanty pro { $version } nelze aktualizovat: { $reason }. { $fallback }
ui-replay-constants_fallback_kept = Ponechávají se již uložené konstanty.
ui-replay-constants_fallback_published = Používají se konstanty zveřejněné pro build { $build }.
ui-replay-constants_fallback_embedded = Používají se vestavěné konstanty.
ui-replay-copy_latest_log = Kopírovat poslední protokol do schránky
ui-replay-load_alt_perspective = Načíst pohled druhého týmu...
ui-replay-load_alt_perspective_failed = Nepodařilo se sloučit záznam: { $error }
ui-replay-not_enough_memory = Nedostatek paměti pro načtení herních dat tohoto záznamu: je potřeba { $needed } a k dispozici je { $available }. Zavřete ostatní programy a otevřete záznam znovu.
ui-replay-load_alt_perspective_limit = Tato bitva se již čte z { $limit ->
    [one] { $limit } dalšího záznamu
    [few] { $limit } dalších záznamů
   *[other] { $limit } dalších záznamů
}
ui-replay-consumable_charges_remaining = Zbývá { $remaining } z { $total ->
    [one] { $total } nabití
    [few] { $total } nabití
   *[other] { $total } nabití
}
ui-replay-consumable_charges_unlimited = Použito { $used } (neomezený počet nabití)
ui-replay-consumable_header_remaining = Zbývá
ui-replay-consumable_header_total = Celkem
ui-replay-consumable_charges_infinite = ∞
ui-replay-consumable_sent_to = { $count ->
    [1] Odesláno pro { $ship } ({ $player })
   *[other] Odesláno pro { $ship } ({ $player }) x{ $count }
}
ui-replay-consumable_received_from = { $count ->
    [1] { $consumable } od { $ship } ({ $player })
   *[other] { $consumable } od { $ship } ({ $player }) x{ $count }
}
ui-replay-sections-supports_received = Přijatý podpůrný spotřební materiál ({ $total }):
ui-replay-autoload_latest = Automaticky načíst nejnovější záznam
ui-replay-autoload_latest_tooltip = Otevřít bitvu, jakmile ji hra dokončí zapisovat
ui-replay-anonymize_names = Anonymizovat jména hráčů
ui-replay-anonymize_names_tooltip = Zobrazit vygenerovaná jména místo jmen hráčů a klanových zkratek. Exporty zachovají skutečná jména.
ui-replay-hide_test_ship_stats = Skrýt statistiky testovacích lodí
ui-replay-hide_test_ship_stats_tooltip = Zobrazit NDA místo poškození, zničení a hodnocení u bitev odehraných na testovací lodi.
ui-replay-show_without_game_data = Zobrazit záznamy bez herních dat
ui-replay-show_without_game_data_tooltip = Vypsat záznamy z verzí hry, které nejsou nainstalované ani v mezipaměti herních dat. Nelze je otevřít, dokud se herní data dané verze nestáhnou.
ui-replay-group_win_rate_all_modes = Započítat všechny herní režimy do míry výher skupin
ui-replay-group_win_rate_all_modes_tooltip = Ve výchozím stavu záhlaví skupin počítají pouze náhodné a hodnocené bitvy. Po zapnutí se počítají všechny herní režimy a míra výher není barevně odlišena, protože barvy jsou kalibrovány pro náhodné bitvy.
ui-replay-select_replay = Vyberte záznam
ui-replay-drop_hint = Přetáhněte sem záznam pro jeho otevření, nebo složku pro zobrazení jejích záznamů
ui-replay-scanning = Prohledávání záznamů...
ui-replay-scanning_count = Čtení záznamu { $done } z { $total }
ui-replay-no_replays_in = Ve složce { $folder } nejsou žádné záznamy
ui-replay-listing_failed = Záznamy zde nelze vypsat: { $reason }
ui-replay-drop_folder_hint = Přetáhněte složku do okna a zobrazí se na vlastní kartě
ui-replay-new_tag = Nový
ui-replay-loading_game_data = Načítání herních dat...
ui-replay-game_data_failed = Nepodařilo se načíst herní data: { $error }
ui-replay-group_label = Seskupení záznamů
ui-replay-column_filters = Filtry sloupců
ui-replay-row_elements = Prvky řádku
ui-replay-row_element_personal_rating = Osobní hodnocení
ui-replay-row_element_match_contribution = Příspěvek k zápasu
ui-replay-row_element_division = Divize
ui-replay-row_element_twitch = Chat Twitch
ui-replay-row_element_damage = Poškození
ui-replay-row_element_kills = Zabití
ui-replay-row_element_time = Čas bitvy
ui-replay-listing_options = Možnosti výpisu
ui-replay-open = Otevřít
ui-replay-open_file = Otevřít soubor záznamu...
ui-replay-check_game_data = Zkontrolovat herní data
ui-replay-check_game_data_tooltip = Zkontrolovat herní data potřebná pro záznamy v tomto adresáři
ui-replay-close_side_panel = Zavřít panel
ui-replay-nda = NDA
ui-replay-chat = Chat
ui-replay-game_chat = Herní chat
ui-replay-save_to_file = Uložit do souboru
ui-replay-chat_copied = Chat zkopírován
ui-replay-copy_message = Kopírovat zprávu
ui-replay-actions = Akce
ui-replay-row_actions_hint = Akce hráče (nebo klikněte pravým tlačítkem na řádek)
ui-replay-section_match = Zápas
ui-replay-section_export = Export
ui-replay-section_debug = Ladění
ui-replay-timeline = Časová osa zápasu
ui-replay-row_not_indexed = neindexováno
ui-replay-hover_survived = Přežil
ui-replay-hover_sunk = Potopen
ui-replay-hover_not_indexed = Neindexováno
ui-replay-row_kills = { $count } zabití
ui-replay-row_survived = naživu
ui-replay-row_sunk = potopen
ui-replay-row_division = Divize: { $members }
ui-replay-export_results_json = Výsledky: JSON
ui-replay-export_results_cbor = Výsledky: CBOR
ui-replay-export_results_csv = Výsledky: CSV
ui-replay-timeline_filter_all = Vše
ui-replay-timeline_filter_none = Nic
ui-replay-timeline_search_hint = Hledat loď nebo hráče
ui-replay-timeline_no_events = Nebyly zjištěny žádné významné události.
ui-replay-timeline_no_matches = Aktuálnímu filtru neodpovídají žádné události.
ui-replay-timeline_parsing = Zpracování událostí...
ui-replay-timeline_failed = Nepodařilo se získat časovou osu zápasu: { $error }
ui-replay-timeline_retry = Zkusit znovu
ui-replay-timeline_export_tooltip = Platí pro události, které jsou po filtrování vidět.
ui-replay-timeline_copied = Časová osa zkopírována
ui-replay-timeline_event_copied = Událost zkopírována
ui-replay-timeline_saved = Časová osa uložena do { $path }
ui-replay-timeline_save_failed = Časovou osu se nepodařilo uložit: { $error }
ui-replay-timeline_kind_health_lost = Těžké poškození
ui-replay-timeline_kind_death = Zničeno
ui-replay-timeline_kind_cap_contested = Sporný bod
ui-replay-timeline_kind_cap_flipped = Bod obsazen
ui-replay-timeline_kind_cap_being_captured = Bod se obsazuje
ui-replay-timeline_kind_radar = Použit radar
ui-replay-timeline_kind_support_consumable = Podpůrný spotřební materiál
ui-replay-timeline_kind_advantage = Změna výhody
ui-replay-timeline_kind_disconnected = Odpojení

## ui.replay.context
ui-replay-context-open_in_new_tab = Otevřít v nové kartě
ui-replay-context-copy_cell = Kopírovat buňku
ui-replay-context-copy_row = Kopírovat řádek
ui-replay-context-copy_table = Kopírovat tabulku
ui-replay-context-copy_row_markdown = Kopírovat řádek jako Markdown
ui-replay-context-copy_table_markdown = Kopírovat tabulku jako Markdown
ui-replay-context-pin_column = Připnout sloupec
ui-replay-context-unpin_column = Odepnout sloupec
ui-replay-context-copied = Zkopírováno
ui-replay-context-copy_path = Kopírovat cestu
ui-replay-context-copy_replays = { $count ->
    [one] Kopírovat záznam
    [few] Kopírovat { $count } záznamy
   *[other] Kopírovat { $count } záznamů
}
ui-replay-context-copy_paths = { $count ->
    [one] Kopírovat cestu
    [few] Kopírovat { $count } cesty
   *[other] Kopírovat { $count } cest
}
ui-replay-context-show_in_explorer = Zobrazit v průzkumníku souborů
ui-replay-context-show_replay_controls = Zobrazit ovládání záznamu
ui-replay-context-open_in_game = Otevřít ve hře
ui-replay-open_in_game-game_running = Pro přehrání záznamu zavřete hru.
ui-replay-context-render_replay = Vykreslit záznam
ui-replay-render = { ui-replay-context-render_replay }
ui-replay-context-set_session_stats = Nastavit jako statistiky relace ({ $count ->
    [one] { $count } záznam
    [few] { $count } záznamy
   *[other] { $count } záznamů
})
ui-replay-context-add_session_stats = Přidat ke statistikám relace ({ $count ->
    [one] { $count } záznam
    [few] { $count } záznamy
   *[other] { $count } záznamů
})
ui-replay-context-render_to_video = { $count ->
    [one] Exportovat jako video
    [few] Exportovat { $count } záznamy jako video
   *[other] Exportovat { $count } záznamů jako video
}
ui-replay-context-render_to_clipboard = { $count ->
    [one] Exportovat do schránky
    [few] Exportovat { $count } záznamy do schránky
   *[other] Exportovat { $count } záznamů do schránky
}
ui-replay-context-generate_stats_card = { $count ->
    [one] Vytvořit kartu statistik
    [few] Vytvořit kartu statistik ({ $count } záznamy)
   *[other] Vytvořit kartu statistik ({ $count } záznamů)
}
ui-replay-context-share_on_shipbuilds = Sdílet záznam na ShipBuilds

## ui.replay.share
ui-replay-share-description = Záznam se nahraje na ShipBuilds.com a vykreslí, aby si ho mohl přehrát kdokoli s odkazem. Anonymizace nahradí jména hráčů a klanové zkratky, ale ne text zpráv v chatu.
ui-replay-share-anonymize = Anonymizovat jména hráčů
ui-replay-share-share = Sdílet
ui-replay-share-uploading = Nahrávání záznamu na ShipBuilds...
ui-replay-share-link_copied = Odkaz ke sdílení zkopírován: { $url }
ui-replay-share-render_failed = ShipBuilds nedokázal tento záznam vykreslit. Jeho verze hry možná ještě není podporována.
ui-replay-share-open = Otevřít
ui-replay-share-too_large = Záznam je větší než 10 MiB, které ShipBuilds přijímá.
ui-replay-share-unreadable = ShipBuilds nedokázal záznam přečíst: { $reason }
ui-replay-share-rate_limited = ShipBuilds omezuje, jak často lze záznamy sdílet. Zkuste to znovu za několik minut.
ui-replay-share-queue_full = Fronta vykreslování ShipBuilds je plná. Zkuste to znovu za { $seconds } s.
ui-replay-share-queue_full_later = Fronta vykreslování ShipBuilds je plná. Zkuste to znovu za chvíli.
ui-replay-share-failed = Záznam nelze sdílet: { $error }

## ui.replay.column
ui-replay-column-visibility = Viditelné sloupce
ui-replay-column-reset_visibility = Obnovit výchozí sloupce
ui-replay-column-none_visible = Nejsou viditelné žádné sloupce hráčů.
ui-replay-column-player_name = Jméno hráče
ui-replay-column-base_xp = Základní XP
ui-replay-column-ship_name = Název lodi
ui-replay-column-hits = Zásahy
ui-replay-column-heals = Opravy
ui-replay-column-heals_tooltip = Počet aktivací opravného týmu (Repair Party) zaznamenaných u tohoto hráče. U lodí, které nebyly vykresleny na obrazovce (tj. nepřátelských lodí, které nebyly nikdy spatřeny), může být nepřesný.
ui-replay-column-heals_no_repair_tooltip = Tato loď nemá opravný tým (Repair Party).
ui-replay-column-kills = Zabití
ui-replay-column-observed_damage = Pozorované poškození
ui-replay-column-actual_damage = Skutečné poškození
ui-replay-column-potential_damage = Potenciální poškození
ui-replay-column-time_lived = Doba přežití
ui-replay-column-fires = Požáry
ui-replay-column-floods = Záplavy
ui-replay-column-citadels = Citadely
ui-replay-column-crits = Kritická zasažení
ui-replay-column-received_damage = Obdržené poškození
ui-replay-column-distance_traveled = Ujetá vzdálenost
ui-replay-column-skills = Dovednosti
ui-replay-column-personal_rating = PR
ui-replay-column-match_contribution = MC

## ui.rating
ui-rating-personal_rating = Osobní hodnocení
ui-rating-match_contribution = Přínos v bitvě
ui-rating-versus_average = vs průměr
ui-rating-damage = Poškození
ui-rating-kills = Zabití
ui-rating-wins = Výhra
ui-rating-team_damage_share = Podíl na poškození týmu
ui-rating-tanking = Přitažená palba
ui-rating-spotting = Pozorování
ui-rating-objectives = Cíle
ui-rating-anti_air = Protiletadlová obrana
ui-rating-torpedo_warnings = Varování před torpédy
ui-rating-critical_bursts = Kritické zásahy
ui-rating-unrated_early_exit = Bez MC: záznam skončil dříve než bitva
ui-rating-mc_unrated_battle_type = Bez MC: přínos v bitvě se počítá jen pro náhodné a hodnocené bitvy

## ui.rating.detail
ui-rating-detail-versus_expected = { $actual } vs { $expected } očekáváno
ui-rating-detail-wins = { $actual } výher vs { $expected } očekáváno
ui-rating-detail-weighted_damage = { $actual } vs { $expected } očekáváno, poškození torpédoborců a ponorek x1,2
ui-rating-detail-team_damage_share = { $share }% poškození týmu nepřátelům, rovnoměrný podíl je { $even }%
ui-rating-detail-tanking = { $potential } potenciálního poškození, { $class }x průměr třídy, { $team }x rovnoměrný podíl týmu
ui-rating-detail-spotting = { $damage } poškození z pozorování (průměr třídy { $baseline }), pozorováno { $ships } HP lodí (průměr { $ships_baseline })
ui-rating-detail-objectives = Body: { $capture } obsazování, { $block } blokování, { $reset } resetování, { $battle_end } drženo na konci, { $hold } držení (počítáno čtvrtinou)
ui-rating-detail-anti_air_planes = { $strike ->
    [one] { $strike } útočné letadlo
    [few] { $strike } útočná letadla
   *[other] { $strike } útočných letadel
}, { $support ->
    [one] { $support } stíhačka nebo průzkumné letadlo
    [few] { $support } stíhačky a průzkumná letadla
   *[other] { $support } stíhaček a průzkumných letadel
}
ui-rating-detail-anti_air_damage = { $damage } protiletadlového poškození
ui-rating-detail-torpedo_warnings = { $threatening ->
    [one] Odhaleno { $threatening } hrozící torpédo
    [few] Odhalena { $threatening } hrozící torpéda
   *[other] Odhaleno { $threatening } hrozících torpéd
}
ui-rating-detail-critical_bursts = { $count ->
    [one] { $count } kritický zásah
    [few] { $count } kritické zásahy
   *[other] { $count } kritických zásahů
}: { $bursts }. Viditelné jen u lodí poblíž nahrávajícího hráče
ui-rating-detail-critical_burst = { $share }% lodi { $ship } za { $seconds } s
ui-rating-detail-critical_burst_at_once = { $share }% lodi { $ship } najednou

## ui.personal_rating
ui-personal_rating-unrated_hover = Osobní hodnocení se vztahuje pouze na náhodné a hodnocené bitvy.

## ui.rating.basis
ui-rating-basis-static = Statické
ui-rating-basis-dynamic = Dynamické
ui-rating-basis-static_explained = Statické: měřeno vůči pevné konstantě nebo základu třídy
ui-rating-basis-dynamic_explained = Dynamické: měřeno vůči očekávaným hodnotám wows-numbers nebo ostatním hráčům v této bitvě

## ui.replay.group
ui-replay-group-date = Datum
ui-replay-group-ship = Loď
ui-replay-group-none = Žádné

## ui.replay.player
ui-replay-player-hidden_profile = Hráč má skrytý profil
ui-replay-player-never_connected = Hráč se nikdy nepřipojil k zápasu
ui-replay-player-disconnected_at = Odpojení
ui-replay-player-reconnected_at = Opětovné připojení
ui-replay-player-disconnect_duration = Doba trvání
ui-replay-player-reconnect_unknown = Nezaznamenáno

## ui.replay.build
ui-replay-build-open_shiptool = Otevřít build v ShipTool
ui-replay-build-open_in_ship_builder = Otevřít build ve WoWs SB
ui-replay-build-copy_link = Kopírovat odkaz na build
ui-replay-build-copy_short_link = Kopírovat krátký odkaz na build
ui-replay-build-link_copied = Odkaz na build zkopírován
ui-replay-build-open_wows_numbers = Otevřít stránku WoWs Numbers
ui-replay-build-not_spotted = Tato loď nebyla nikdy spatřena. Informace o buildu nejsou dostupné.

## ui.replay.sections
ui-replay-sections-achievements = Úspěchy
ui-replay-sections-ribbons = Stuhy
ui-replay-sections-modules = Moduly:
ui-replay-sections-modules_none = Žádné moduly
ui-replay-sections-signals = Signální vlajky:
ui-replay-sections-loadout = Výbava:
ui-replay-sections-loadout_none = Žádná výbava
ui-replay-sections-captain_skills = Dovednosti kapitána:
ui-replay-sections-captain_skills_none = Žádné dovednosti kapitána
ui-replay-sections-consumables = Spotřební materiál:
ui-replay-sections-fire_chance = Efektivní šance na požár
ui-replay-sections-fire_chance_expected = očekáváno
ui-replay-sections-fire_chance_fires = { $fires ->
    [one] { $fires } požár
    [few] { $fires } požáry
   *[other] { $fires } požárů
}
ui-replay-sections-fire_chance_eligible_hits = { $hits ->
    [one] { $hits } zásah, který jej mohl založit
    [few] { $hits } zásahy, které jej mohly založit
   *[other] { $hits } zásahů, které jej mohly založit
}
ui-replay-sections-fire_chance_ships = na { $ships ->
    [one] { $ships } cílové lodi
    [few] { $ships } cílových lodích
   *[other] { $ships } cílových lodích
}
ui-replay-sections-fire_chance_expected_fires = očekáváno { $fires } požárů
ui-replay-sections-fire_chance_per_ship = Podle cílové lodi
ui-replay-sections-fire_chance_no_eligible_hits = žádné zásahy, které mohly založit požár
ui-replay-sections-fire_chance_formula = Vzorec šance na požár u útočníka
ui-replay-sections-fire_chance_formula_base = základní burnProb
ui-replay-sections-fire_chance_formula_clamped = omezeno
ui-replay-sections-fire_chance_breakdown = Rozpad
ui-replay-sections-fire_chance_shells_fired = { $count ->
    [one] vystřelený granát HE
    [few] vystřelené granáty HE
   *[other] vystřelených granátů HE
}
ui-replay-sections-fire_chance_he_hits = { $count ->
    [one] zásah HE do lodi
    [few] zásahy HE do lodi
   *[other] zásahů HE do lodi
}
ui-replay-sections-fire_chance_no_target_ship = { $count ->
    [one] zásah HE nepřiřaditelný k cílové lodi
    [few] zásahy HE nepřiřaditelné k cílové lodi
   *[other] zásahů HE nepřiřaditelných k cílové lodi
}
ui-replay-sections-fire_chance_eligible = mohlo založit požár
ui-replay-sections-fire_chance_ribbons = { $count ->
    [one] stuha SetFire
    [few] stuhy SetFire
   *[other] stuh SetFire
}
ui-replay-sections-fire_chance_ribbons_credited = přiřazeno ke granátu
ui-replay-sections-fire_chance_ribbons_uncredited = nepřiřazeno
ui-replay-sections-fire_chance_unattributed_no_burn_state = žádná změna stavu hoření, ke které by to šlo přiřadit
ui-replay-sections-fire_chance_unattributed_already_credited = blízký zásah už použil dřívější požár
ui-replay-sections-fire_chance_unattributed_secondary_contest = stejně dobře jej mohla založit naše vlastní sekundární výzbroj
ui-replay-sections-fire_chance_unattributed_hit_contest = každý náš blízký zásah byl nejednoznačný s jiným
ui-replay-sections-fire_chance_unattributed_all_excluded = každý náš blízký zásah byl už vyloučen
ui-replay-sections-fire_chance_unattributed_none_could_burn = žádný náš blízký zásah nemohl založit požár
ui-replay-sections-fire_chance_unattributed_no_hit = v daném okně nedopadl žádný náš zásah
ui-replay-sections-fire_chance_not_applicable = oběť už byla zničena, nelze použít
ui-replay-sections-fire_chance_copied = Rozpad šance na požár zkopírován
ui-replay-sections-fire_chance_click_to_copy = Kliknutím zkopírujete tento rozpad
ui-replay-sections-fire_chance_exclusion_already_burning = sekce už hoří
ui-replay-sections-fire_chance_exclusion_victim_build_unknown = build oběti neznámý, požární zóny mohou být sloučené
ui-replay-sections-fire_chance_exclusion_damage_control_active = aktivní havarijní tým
ui-replay-sections-fire_chance_exclusion_damage_control_unknown = stav havarijního týmu neznámý
ui-replay-sections-fire_chance_exclusion_observation_gap = mezera v pozorování
ui-replay-sections-fire_chance_exclusion_consumable_unreliable = model aktivace spotřebního materiálu není spolehlivý
ui-replay-sections-fire_chance_exclusion_victim_fate_unknown = osud oběti neznámý
ui-replay-sections-fire_chance_exclusion_hit_type_does_not_roll = tento typ zásahu o požár nehází
ui-replay-sections-fire_chance_exclusion_no_geometry = žádná geometrie požárních sekcí
ui-replay-sections-fire_chance_exclusion_impact_unplaceable = dopad nelze umístit na loď, ke které jsme jej přiřadili
ui-replay-sections-fire_chance_exclusion_victim_pose_unknown = pozice oběti v okamžiku dopadu není známa
ui-replay-sections-fire_chance_exclusion_ambiguous_hit = nejednoznačné s jiným naším zásahem
ui-replay-sections-damage_events = Události poškození

## ui.replay.debug
ui-replay-debug-view_raw_metadata = Zobrazit surová metadata hráče
ui-replay-debug-raw_metadata = Surová metadata
ui-replay-debug-raw_results = Surové výsledky
ui-replay-debug-mapped_results = Namapované výsledky
ui-replay-debug-player_metadata = Metadata hráčů
ui-replay-debug-search = Hledat
ui-replay-debug-previous_match = Předchozí shoda (Shift+Enter)
ui-replay-debug-next_match = Další shoda (Enter)

## ui.replay.controls
ui-replay-controls-window_title = Ovládání záznamu
ui-replay-controls-unavailable = Ovládání není dostupné (commands.scheme.xml nebyl nalezen v souborech hry).

## ui.collab
ui-collab-session = Relace
ui-collab-starting = Spouštění relace...
ui-collab-session_active = Relace aktivní
ui-collab-connected_to_session = Připojeno k relaci
ui-collab-session_token = Token relace:
ui-collab-toggle_visibility = Přepnout viditelnost tokenu
ui-collab-copy_token = Kopírovat token
ui-collab-token_copied = Token zkopírován do schránky
ui-collab-copy_web_link = Kopírovat webový odkaz
ui-collab-web_link_copied = Webový odkaz zkopírován do schránky
ui-collab-copy_localhost_link = Kopírovat odkaz localhost
ui-collab-localhost_copied = Odkaz localhost zkopírován do schránky
ui-collab-connected_count = { $count } připojených
ui-collab-promote_cohost = Povýšit na spolupořadatele
ui-collab-permissions = Oprávnění
ui-collab-lock_annotations = Zamknout anotace
ui-collab-lock_settings = Zamknout nastavení
ui-collab-reset_overrides = Obnovit přepsání klienta
ui-collab-reset_overrides_tooltip = Obnovit všechny změny nastavení zobrazení klienta
ui-collab-leave = Odejít
ui-collab-role_host = Hostitel
ui-collab-role_cohost = Spolupořadatel
ui-collab-you = (vy)
ui-collab-display_name = Zobrazované jméno:
ui-collab-display_name_hint = Vaše jméno...
ui-collab-enter_display_name = Nejprve zadejte zobrazované jméno
ui-collab-host_session = Vytvořit relaci
ui-collab-start_session = Zahájit relaci
ui-collab-join_session = Připojit se k relaci
ui-collab-paste_and_join = Vložit token a připojit se
ui-collab-clipboard_empty = Schránka je prázdná
ui-collab-invalid_token = Neplatný token: { $error }
ui-collab-no_runtime = Relaci nelze spustit: chybí běhové prostředí
ui-collab-shared_windows = Sdílená okna
ui-collab-max_boards = Maximálně { $count } taktických tabulí otevřeno
ui-collab-watching = Sledování
ui-collab-waiting_for_frames = Čekání na data bitvy
ui-collab-open = Otevřít
ui-collab-open_for_everyone = Otevřít pro všechny
ui-collab-tactics_board = Taktická tabule

## battle
battle-victory = VÍTĚZSTVÍ
battle-defeat = PORÁŽKA
battle-draw = REMÍZA
battle-battle_starts_in = BITVA ZAČÍNÁ ZA

## finish_type
finish_type-unknown = Bitva skončila
finish_type-extermination = Všechny nepřátelské lodě zničeny
finish_type-base_captured = Základna obsazena
finish_type-timeout = Čas vypršel
finish_type-failure = Mise selhala
finish_type-technical = Technické ukončení
finish_type-score = Dosažen limit skóre
finish_type-score_on_timeout = Vedení ve skóre po vypršení času
finish_type-pve_success = Mise splněna
finish_type-pve_failed = Mise selhala
finish_type-score_zero = Skóre vyčerpáno
finish_type-score_excess = Limit skóre překročen

## death_cause
death_cause-unknown = Neznámá ({ $name })
death_cause-artillery = Hlavní dělostřelectvo
death_cause-secondaries = Sekundární dělostřelectvo
death_cause-torpedo = Torpéda
death_cause-dive_bomber = Pumy
death_cause-aerial_torpedo = Letecká torpéda
death_cause-fire = Požár
death_cause-ramming = Taranování
death_cause-terrain = Terén
death_cause-flooding = Zaplavení
death_cause-mirror = Odražené poškození spojenců
death_cause-sea_mine = Námořní mina
death_cause-special = Speciální
death_cause-depth_charge = Hlubinné pumy
death_cause-aerial_rocket = Rakety
death_cause-detonation = Detonace
death_cause-health = Vyčerpané body výdrže
death_cause-ap_shell = Granát AP
death_cause-he_shell = Granát HE
death_cause-cs_shell = Granát SAP
death_cause-fel = Fel
death_cause-portal = Portál
death_cause-skip_bombs = Odrazové pumy
death_cause-sector_wave = Sektorová vlna
death_cause-acid = Kyselina
death_cause-laser = Laser
death_cause-match = Zápas
death_cause-timer = Časovač
death_cause-aerial_depth_charge = Letecké hlubinné pumy
death_cause-event_1 = Zbraň události 1
death_cause-event_2 = Zbraň události 2
death_cause-event_3 = Zbraň události 3
death_cause-event_4 = Zbraň události 4
death_cause-event_5 = Zbraň události 5
death_cause-event_6 = Zbraň události 6
death_cause-missile = Řízená střela

## ui.replay.kills
ui-replay-kills-destroyed = Zničené lodě
ui-replay-kills-destroyed_by = Zničil
ui-replay-kills-destroyed_no_killer = Zničena

## ui.stats
ui-stats-overview = Přehled
ui-stats-sample_notice = Ukázková data, nikoli zaznamenané hry
ui-stats-div_all = Všechny
ui-stats-div_solo = Solo
ui-stats-div_div = Div
ui-stats-filters = Filtry
ui-stats-own_filters = Vlastní filtr pro tento graf
ui-stats-own_filters_tooltip = Zúžit tento graf bez změny toho, co zobrazují ostatní panely
ui-stats-mode_label = Režim:
ui-stats-clear = Vymazat
ui-stats-pr = PR:
ui-stats-mc = MC:
ui-stats-best_frags = Nejlepší: { $ship } ({ $count } zabití)
ui-stats-max_damage = Max poškození: { $ship } ({ $damage })
ui-stats-total_free_xp = Volné XP: { $xp }
ui-stats-total_gross_credits = Získané kredity: { $credits }
ui-stats-total_net_credits = Čisté kredity: { $credits }
ui-stats-copy_markdown = Kopírovat jako Markdown
ui-stats-copy_image = Kopírovat jako obrázek
ui-stats-copy_image_done = Graf zkopírován do schránky
ui-stats-copy_image_failed = Graf nelze zkopírovat
ui-stats-copy_csv = Kopírovat jako CSV
ui-stats-remove_games_hint = Odstranit všechny hry na { $ship } (Ctrl+klik pro přeskočení potvrzení)
ui-stats-settings = Nastavení
ui-stats-options = Možnosti
ui-stats-ships = Lodě
ui-stats-filter_ships = Filtrovat lodě grafu
ui-stats-all_ships = Všechny
ui-stats-no_ships = Žádné
ui-stats-search_ships = Hledat lodě...
ui-stats-no_ship_matches = Hledání neodpovídá žádná loď
ui-stats-search_statistics = Hledat statistiky
ui-stats-no_statistic_matches = Hledání neodpovídá žádná statistika
ui-stats-ship_selection_count = Vybráno { $selected } z { $total }
ui-stats-all_ships_tooltip = Vybrat všechny odpovídající lodě
ui-stats-no_ships_tooltip = Zrušit výběr odpovídajících lodí
ui-stats-limit_to_recent = Omezit na nedávné bitvy
ui-stats-limit_to_recent_tooltip = V Lodích a Grafech platí limit pro každou loď zvlášť, v Přehledu pro všechny bitvy dohromady.
ui-stats-division_label = Divize:
ui-stats-add_chart = Přidat graf
ui-stats-clear_tooltip = Zapomenout všechny zaznamenané bitvy
ui-stats-clear_failed = Nevymazáno: { $reason }
ui-stats-clear_ship_confirm = Stiskněte znovu pro zapomenutí bitev této lodi
ui-stats-copy_table = Kopírovat tuto tabulku
ui-stats-copied = Zkopírováno do schránky
ui-stats-no_games = Pro aktuální filtry nejsou zaznamenány žádné bitvy
ui-stats-nothing_to_plot = Pro aktuální filtry není co vykreslit
ui-stats-column_ship = Loď
ui-stats-column_battles = Bitvy
ui-stats-column_win_rate = Míra výher
ui-stats-column_avg_damage = Prům. poškození
ui-stats-column_avg_frags = Prům. zabití
ui-stats-frags = { $count } zabití
ui-stats-statistic = Statistika
ui-stats-open_directory_stats = Statistiky adresáře
ui-stats-open_directory_stats_tooltip = Otevřít statistiky všech záznamů v tomto adresáři a jeho podadresářích
ui-stats-directory_stats_unavailable = Herní data se stále načítají
ui-stats-directory_reading_task = Čtení záznamů pro statistiky adresáře...
ui-stats-directory_walking = Vyhledávání záznamů...
ui-stats-directory_scanning = Kontrola { $done } z { $total ->
    [one] { $total } záznamu...
    [few] { $total } záznamů...
   *[other] { $total } záznamů...
}
ui-stats-directory_reading = Čtení { $done } z { $total ->
    [one] { $total } záznamu...
    [few] { $total } záznamů...
   *[other] { $total } záznamů...
}
ui-stats-directory_reload = Znovu načíst
ui-stats-directory_reload_tooltip = Znovu přečíst záznamy v tomto adresáři
ui-stats-open_search_stats_tooltip = Otevřít statistiky všech záznamů, které odpovídají tomuto dotazu
ui-stats-search_reading_task = Čtení záznamů pro statistiky hledání...
ui-stats-search_reload_tooltip = Znovu spustit dotaz a přečíst odpovídající záznamy
ui-stats-search_all_replays = Všechny záznamy
ui-stats-directory_skipped = { $count ->
    [one] Přeskočen { $count } záznam
    [few] Přeskočeny { $count } záznamy
   *[other] Přeskočeno { $count } záznamů
}
ui-stats-directory_skipped_detail =
    Nečitelné: { $unreadable }
    Chybí herní data pro jejich build: { $missing_build }
    Bez výsledků bitvy: { $no_results }
ui-stats-chart = Graf
ui-stats-combine_ships = Sloučit lodě
ui-stats-running_average = Klouzavý průměr
ui-stats-value_labels = Popisky hodnot
ui-stats-reset_view = Obnovit zobrazení
ui-stats-keep_current_layout = Ponechat současné rozložení
ui-stats-session_title = Statistiky relace
ui-stats-session_manual = Ručně
ui-stats-session_since_opened = Od spuštění aplikace
ui-stats-session_manual_tooltip = Relace obsahuje bitvy, které odehrajete, a záznamy, které nastavíte nebo přidáte ze seznamu záznamů. Uchovává se mezi spuštěními.
ui-stats-session_since_opened_tooltip = Relace obsahuje každou bitvu, která začala v { $time } nebo později, kdy byla aplikace spuštěna. Vaše ruční relace je zachována a vrátí se, když přepnete na Ručně.
ui-stats-session_battles = { $count ->
    [one] { $count } bitva
    [few] { $count } bitvy
   *[other] { $count } bitev
}
ui-stats-session_chip_manual = Relace: { $battles }
ui-stats-session_chip_since = Relace od { $time }: { $battles }
ui-stats-session_empty_title = V této relaci zatím nejsou žádné bitvy
ui-stats-session_empty_manual = Odehrané bitvy se přidají do relace po jejich skončení. Záznamy můžete také nastavit nebo přidat z nabídky seznamu záznamů.
ui-stats-session_empty_since = Bitvy, které začnou po { $time }, se přidají do relace po jejich skončení.
ui-stats-session_set_add_unavailable = Relace obsahuje bitvy od { $time }. Přepněte na Ručně, abyste mohli nastavit nebo přidat záznamy.
ui-stats-clear_unavailable_since = Relace od spuštění aplikace se neukládá. Přepněte na Ručně, abyste vymazali uloženou relaci.
ui-stats-charts_save_failed = Nastavení grafů nebylo uloženo: { $reason }
ui-stats-layout_save_failed = Rozložení grafů nebylo uloženo: { $reason }
ui-stats-axis_game = Bitva
ui-stats-chart_hover_game = Bitva { $number }, { $time }
ui-stats-series_average = { $stat } (průměr)
ui-stats-series_running = { $stat } (klouzavý)
ui-stats-series_more = +{ $count } dalších
ui-stats-mode_random = Náhodné
ui-stats-mode_ranked = Hodnocené
ui-stats-mode_other = Ostatní
ui-stats-win_rate_rated_only = Míra výher zahrnuje pouze náhodné a hodnocené bitvy
ui-stats-win_rate_breakdown_line = { $mode }: { $rate } (bitev: { $battles })
ui-stats-matches = Zápasy
ui-stats-column_time = Čas
ui-stats-column_mode = Režim
ui-stats-column_result = Výsledek
ui-stats-keep_game = Započítat tuto hru do statistik
ui-stats-leave_out_game = Vynechat tuto hru ze statistik
ui-stats-leave_out_ship = Vynechat všechny hry s { $ship }
ui-stats-leave_out_ship_hint = Vynechat { $ship } ze statistik
ui-stats-keep_all_games = Započítat všechny hry
ui-stats-keep_all_games_tooltip = Znovu započítat všechny ručně vynechané hry
ui-stats-left_out_only = Pouze vynechané
ui-stats-match_count = { $shown } z { $total ->
    [one] { $total } hry
    [few] { $total } her
   *[other] { $total } her
}, vynecháno { $left_out }
ui-stats-no_matches = Aktuálním filtrům neodpovídají žádné hry
ui-stats-search_matches = Hledat podle lodi...
ui-stats-ship_filter_tooltip = Vyberte, které lodě se započítají do statistik
ui-stats-keep_ships_tooltip = Započítat všechny odpovídající lodě
ui-stats-leave_out_ships_tooltip = Vynechat všechny odpovídající lodě ze statistik
ui-stats-dates = Data
ui-stats-all_dates = Všechna data
ui-stats-clear_dates = Zobrazit všechna data
ui-stats-games_left_out = { $count ->
    [one] Vynechána { $count } hra
    [few] Vynechány { $count } hry
   *[other] Vynecháno { $count } her
}
ui-stats-reset_filters = Obnovit filtry
ui-stats-reset_filters_tooltip = Zobrazit všechny hry: bez limitu, rozsahu dat, divize, režimu ani vynechaných lodí a her

## ui.stats.card
ui-stats-card-no_selection = Nejprve vyberte záznamy pro kartu v seznamu záznamů.
ui-stats-card-no_game_data = Záznamy nelze přečíst, dokud se nenačtou herní data.
ui-stats-card-reading = Čtení bitev pro kartu statistik: { $done } z { $total }
ui-stats-card-read_failed = Bitvy pro kartu statistik nelze přečíst: { $reason }
ui-stats-card-dialog_title = Karta statistik
ui-stats-card-title_label = Název
ui-stats-card-copy = Kopírovat jako obrázek
ui-stats-card-copy_section = Kopírovat tuto sekci jako obrázek
ui-stats-card-copied = Karta statistik zkopírována do schránky
ui-stats-card-copy_failed = Kartu statistik nelze zkopírovat: { $reason }
ui-stats-card-save = Uložit jako PNG
ui-stats-card-save_title = Uložit kartu statistik
ui-stats-card-saved = Karta statistik uložena do { $path }
ui-stats-card-save_failed = Kartu statistik nelze uložit: { $reason }
ui-stats-card-close = Zavřít
ui-stats-card-nothing_shown = Zapněte sekci, aby se zde zobrazila.
ui-stats-card-battles = Bitvy
ui-stats-card-default_title = { $kind } { $dates }
ui-stats-card-date_range = { $first } - { $last }
ui-stats-card-battle_count = { $count ->
    [one] { $count } bitva
    [few] { $count } bitvy
   *[other] { $count } bitev
}
ui-stats-card-section-overview = Přehled
ui-stats-card-section-endings = Jak bitvy skončily
ui-stats-card-section-lengths = Délka bitev
ui-stats-card-section-players = Hráči
ui-stats-card-section-trades = Výměna HP
ui-stats-card-section-ships = Podle lodi
ui-stats-card-section-tiers = Podle úrovně
ui-stats-card-section-classes = Podle třídy
ui-stats-card-section-nations = Podle národa
ui-stats-card-section-maps = Podle mapy
ui-stats-card-section-opponents = Soupeřící klany
ui-stats-card-section-battles = Bitvy
ui-stats-card-total_battles = Bitvy
ui-stats-card-wins_label = Výhry
ui-stats-card-losses_label = Prohry
ui-stats-card-draws_label = Remízy
ui-stats-card-count_share = { $count } ({ $share })
ui-stats-card-avg_damage = Prům. poškození
ui-stats-card-avg_frags = Prům. zabití
ui-stats-card-avg_base_xp = Prům. základní XP
ui-stats-card-avg_spotting = Prům. poškození z pozorování
ui-stats-card-avg_potential = Prům. potenciální poškození
ui-stats-card-survival_rate = Přežití
ui-stats-card-stomps = Drtivé výhry
ui-stats-card-stomps_hint = Výhry, které skončily do { $minutes } min od začátku bitvy.
ui-stats-card-stomped = Drtivé prohry
ui-stats-card-stomped_hint = Prohry, které skončily do { $minutes } min od začátku bitvy.
ui-stats-card-close_wins = Těsné výhry
ui-stats-card-close_losses = Těsné prohry
ui-stats-card-close_hint = Rozhodnuté limitem bodů nebo časem při rozdílu týmů nejvýše { $points } bodů, nebo rozhodnuté jinak, když na hodinách zbývalo { $seconds } s nebo méně.
ui-stats-card-ending-elimination = Tým zničen
ui-stats-card-ending-points_limit = Dosažen limit bodů
ui-stats-card-ending-timeout = Bodový náskok při vypršení času
ui-stats-card-ending-points_depleted = Došly body
ui-stats-card-ending-base_captured = Základna obsazena
ui-stats-card-ending-other = Jiné
ui-stats-card-ending-unknown = Neznámé
ui-stats-card-length_min = Nejkratší
ui-stats-card-length_median = Medián
ui-stats-card-length_mode = Nejčastější
ui-stats-card-length_mode_value = { $minute }-{ $next } min
ui-stats-card-length_mode_hint = { $count ->
    [one] V této minutě skončila { $count } bitva.
    [few] V této minutě skončily { $count } bitvy.
   *[other] V této minutě skončilo { $count } bitev.
}
ui-stats-card-length_max = Nejdelší
ui-stats-card-tier = Úroveň { $tier }
ui-stats-card-hp_ratio = { $ratio }x
ui-stats-card-column-ending = Konec
ui-stats-card-column-wins = Výhry
ui-stats-card-column-share_of_wins = Z výher
ui-stats-card-column-losses = Prohry
ui-stats-card-column-share_of_losses = Z proher
ui-stats-card-column-player = Hráč
ui-stats-card-column-battles = Bitvy
ui-stats-card-column-recorded = Nahráno
ui-stats-card-column-avg_damage = Prům. poškození
ui-stats-card-column-avg_spotting = Prům. pozorování
ui-stats-card-column-avg_potential = Prům. potenciální
ui-stats-card-column-hp_dealt = Způsobeno / vlastní HP
ui-stats-card-column-hp_received = Přijato / vlastní HP
ui-stats-card-column-enemies_damaged = Zasažení nepřátelé
ui-stats-card-column-target_classes = Poškození podle třídy cíle
ui-stats-card-column-clan = Klan
ui-stats-card-column-result = Výsledek
ui-stats-card-column-map = Mapa
ui-stats-card-column-ship = Loď
ui-stats-card-column-tier = Úroveň
ui-stats-card-column-class = Třída
ui-stats-card-column-nation = Národ
ui-stats-card-column-length = Délka
ui-stats-card-column-damage = Poškození
ui-stats-card-column-win_rate = Míra výher
ui-stats-card-result_win = V
ui-stats-card-result_loss = P
ui-stats-card-result_draw = R
ui-stats-card-result_unknown = ?
ui-stats-card-class_short-carrier = CV
ui-stats-card-class_short-battleship = BB
ui-stats-card-class_short-cruiser = CA
ui-stats-card-class_short-destroyer = DD
ui-stats-card-class_short-submarine = SS
ui-stats-card-more_rows = +{ $count } další
ui-stats-card-note_unreported = { $count ->
    [one] { $count } bitva je z verze bez výsledků bitev; její poškození, zabití, pozorování a XP se nezapočítávají.
    [few] { $count } bitvy jsou z verze bez výsledků bitev; jejich poškození, zabití, pozorování a XP se nezapočítávají.
   *[other] { $count } bitev je z verze bez výsledků bitev; jejich poškození, zabití, pozorování a XP se nezapočítávají.
}
ui-stats-card-note_undecided = { $count ->
    [one] { $count } bitva nemá zaznamenaný výsledek.
    [few] { $count } bitvy nemají zaznamenaný výsledek.
   *[other] { $count } bitev nemá zaznamenaný výsledek.
}
ui-stats-card-note_no_results = { $count ->
    [one] { $count } záznam nemá výsledky bitvy (předčasný odchod nebo nedokončeno) a nezapočítává se.
    [few] { $count } záznamy nemají výsledky bitvy (předčasný odchod nebo nedokončeno) a nezapočítávají se.
   *[other] { $count } záznamů nemá výsledky bitvy (předčasný odchod nebo nedokončeno) a nezapočítávají se.
}
ui-stats-card-note_missing_build = { $count ->
    [one] { $count } záznam je z verze hry, pro kterou zde nejsou herní data, a nezapočítává se.
    [few] { $count } záznamy jsou z verzí hry, pro které zde nejsou herní data, a nezapočítávají se.
   *[other] { $count } záznamů je z verzí hry, pro které zde nejsou herní data, a nezapočítávají se.
}
ui-stats-card-note_unreadable = { $count ->
    [one] { $count } záznam nelze přečíst a nezapočítává se.
    [few] { $count } záznamy nelze přečíst a nezapočítávají se.
   *[other] { $count } záznamů nelze přečíst a nezapočítávají se.
}
ui-stats-card-note_merged = { $count ->
    [one] Byl sloučen { $count } další záznam uvedené bitvy.
    [few] Byly sloučeny { $count } další záznamy uvedených bitev.
   *[other] Bylo sloučeno { $count } dalších záznamů uvedených bitev.
}
ui-stats-card-note_unmeasured = { $count ->
    [one] { $count } bitva nemá zaznamenanou délku.
    [few] { $count } bitvy nemají zaznamenanou délku.
   *[other] { $count } bitev nemá zaznamenanou délku.
}
ui-stats-card-note_players = Každý hráč, který nahrál bitvu, a jeho spoluhráči z klanu ve stejném týmu. Nahráno udává počet bitev, které hráč nahrál.
ui-stats-card-note_not_reported = Pomlčka označuje hodnotu, kterou výsledky bitvy neuvedly.
ui-stats-card-note_trades = Způsobené a přijaté poškození jako násobky počátečních HP hráče, podle výsledků bitvy.
ui-stats-card-note_no_targets = Poškození podle cílů chybělo ve výsledcích { $count } z { $total } bitev hráčů.
ui-stats-card-note_unnamed_opponents = { $count ->
    [one] { $count } bitva neměla jediný soupeřící klan.
    [few] { $count } bitvy neměly jediný soupeřící klan.
   *[other] { $count } bitev nemělo jediný soupeřící klan.
}

## ui.stats.table
ui-stats-table-min = Min
ui-stats-table-max = Max
ui-stats-table-total = Celkem
ui-stats-table-average = Průměr
ui-stats-chart_line = Čárový
ui-stats-chart_bar = Sloupcový

## ui.player_tracker
ui-player_tracker-populate_from_replays = Naplnit daty ze záznamů
ui-player_tracker-find_matches = Najít zápasy
ui-player_tracker-open_wows_numbers = Otevřít na wows-numbers
ui-player_tracker-open_shipbuilds = Otevřít buildy na shipbuilds
ui-player_tracker-subtab_players = Hráči
ui-player_tracker-filter_hint = Filtrovat podle hráče nebo klanu...
ui-player_tracker-time_period = Časové období
ui-player_tracker-allies = Spojenci
ui-player_tracker-enemies = Nepřátelé
ui-player_tracker-live_no_directory = Nastavte adresář World of Warships pro sledování bitev
ui-player_tracker-live_checking = Kontrola probíhající bitvy...
ui-player_tracker-live_none = Žádná bitva neprobíhá
ui-player_tracker-live_loading_build = Načítání dat lodí pro tento build; názvy a třídy se doplní po načtení.
ui-player_tracker-live_build_load_failed = Herní data této bitvy se nepodařilo načíst: { $reason }
ui-player_tracker-session_matches = Zápasy relace
ui-player_tracker-session_match_none = Vyberte zápas relace
ui-player_tracker-session_match_ship = { $time } - { $ship }
ui-player_tracker-session_match_latest = Poslední zápas - { $match_label }
ui-player_tracker-session_matches_hint = Zápasy se uchovávají, dokud aplikaci nezavřete.
ui-player_tracker-waiting_for_index = Čekání na index záznamů
ui-player_tracker-loading_clans = Načítání klanů...
ui-player_tracker-loading_players = Načítání hráčů...
ui-player_tracker-index_failed = Index nelze přečíst: { $reason }
ui-player_tracker-no_players = Pro toto období nejsou indexováni žádní hráči
ui-player_tracker-note_not_saved = Neuloženo: { $reason }
ui-player_tracker-subtab_current_match = Aktuální zápas
ui-player_tracker-encounters_hover = Spatřen celkem { $total ->
    [one] { $total }krát
    [few] { $total }krát
   *[other] { $total }krát
}, { $range } ve zvoleném časovém rozmezí. Naposledy { $last }.
ui-player_tracker-never_encountered = Dosud nespatřen
ui-player_tracker-copy_wg_id = Kliknutím zkopírujete WG ID
ui-player_tracker-copied_wg_id = WG ID { $id } zkopírováno
ui-player_tracker-aliases_hover = Také znám jako: { $names }
ui-player_tracker-notes_hint = Poznámky k tomuto hráči
ui-player_tracker-nickname_hint = Přezdívka zobrazená místo herního jména
ui-player_tracker-real_name_hover = Herní jméno: { $name }
ui-player_tracker-annotation_title = Přezdívka a poznámka pro { $name }
ui-player_tracker-set_nickname = Nastavit přezdívku...
ui-player_tracker-change_nickname = Změnit přezdívku...
ui-player_tracker-clear_nickname = Odebrat přezdívku
ui-player_tracker-add_note = Přidat poznámku...
ui-player_tracker-edit_note = Upravit poznámku...
ui-player_tracker-save_annotation = Uložit
ui-player_tracker-arena_count = { $count ->
    [one] { $count } zaznamenaný zápas
    [few] { $count } zaznamenané zápasy
   *[other] { $count } zaznamenaných zápasů
}
ui-player_tracker-last_encountered_exact = Naposledy potkán { $timestamp }
ui-player_tracker-subtab_clans = Klany
ui-player_tracker-clan_no_data = Zatím nejsou zaznamenána žádná setkání s klany.
ui-player_tracker-find_clan_matches = Najít zápasy, ve kterých se objevuje tato značka. Index nemá pole jen pro klany, takže se shodují i jména hráčů obsahující tuto značku.
ui-player_tracker-clan_sightings_hover = { $range } z nich spadá do zvoleného časového rozmezí.
ui-player_tracker-clan_member_matches = spatřen { $count ->
    [one] v { $count } zápase
    [few] ve { $count } zápasech
   *[other] v { $count } zápasech
}
ui-player_tracker-show_division_mates = Zobrazit spoluhráče z divize
ui-player_tracker-show_division_mates_hover = Počítat zápasy, které jste odehráli v divizi. Ve výchozím stavu vypnuto, protože jste tam tyto hráče potkali jen proto, že jste je pozvali. Ostatní zápasy proti stejným hráčům se počítají vždy.
ui-player_tracker-seen_in_twitch_chat = Viděn v chatu Twitch
ui-player_tracker-seen_in_twitch_chat_hover = Zobrazit jen hráče, jejichž jméno odpovídalo přihlašovacímu jménu v chatu Twitch během zápasu s vámi.
ui-player_tracker-twitch_seen_hover = Viděn v chatu Twitch jako { $logins } { $count ->
    [one] v { $count } zápase
    [few] ve { $count } zápasech
   *[other] v { $count } zápasech
} s vámi
ui-player_tracker-win_rate_overall = Celkově
ui-player_tracker-win_rate_ship = Loď
ui-player_tracker-view_compact = Kompaktní
ui-player_tracker-view_detailed = Podrobné
ui-player_tracker-ship_stats = Statistiky lodi
ui-player_tracker-stats_mode_random = Statistiky náhodných bitev
ui-player_tracker-stats_mode_random_hover = Míry výher, bitvy, poškození a hodnoty lodí pocházejí z náhodných bitev hráčů, ne z bitev tohoto typu.
ui-player_tracker-stats_resolving = Načítání soupisky zápasu...
ui-player_tracker-roster_unavailable = Ze záznamu se nepodařilo načíst soupisku zápasu
ui-player_tracker-stats_fetching = Získávání statistik hráčů...
ui-player_tracker-stats_unavailable = Statistiky nedostupné: { $reason }
ui-player_tracker-stats_rate_limited = Omezení počtu dotazů, další pokus za { $minutes } min
ui-player_tracker-stats_hidden = Profil tohoto hráče je skrytý
ui-player_tracker-stats_no_data = Pro tohoto hráče nejsou žádné statistiky
ui-player_tracker-stats_unplayed_ship = V této lodi nejsou zaznamenány žádné bitvy
ui-player_tracker-pr_overall_hover = PR účtu napříč všemi loděmi
ui-player_tracker-pr_ship_hover = PR v této lodi
ui-player_tracker-win_rate_hover_line = { $label }: { $rate } za { $count ->
    [one] { $battles } bitvu
    [few] { $battles } bitvy
   *[other] { $battles } bitev
}
ui-player_tracker-win_rate_hover_line_damage = { $label }: { $rate } za { $count ->
    [one] { $battles } bitvu
    [few] { $battles } bitvy
   *[other] { $battles } bitev
}, průměrné poškození { $damage }
ui-player_tracker-team_average_win_rate = Prům. WR: { $rate }
ui-player_tracker-team_players = { $count ->
    [one] { $count } hráč
    [few] { $count } hráči
   *[other] { $count } hráčů
}
ui-player_tracker-debug_replay_picker = Ladění: považovat záznam za aktuální zápas
ui-player_tracker-debug_replay_picker_hover = Načte soupisku dokončeného záznamu do této karty, aby šlo vyzkoušet načítání statistik mimo bitvu.
ui-player_tracker-debug_replay_none = Vyberte záznam

## ui.player_tracker.column
ui-player_tracker-column-win_rate = WR
ui-player_tracker-column-personal_rating = PR
ui-player_tracker-column-battles = Bitvy
ui-player_tracker-column-avg_damage = Pošk.
ui-player_tracker-column-encounters = Spatřen
ui-player_tracker-column-clan = Klan
ui-player_tracker-column-player_name = Jméno hráče
ui-player_tracker-column-total_encounters = Celkem setkání
ui-player_tracker-column-encounters_in_range = Setkání v časovém rozmezí
ui-player_tracker-column-last_encountered = Poslední setkání
ui-player_tracker-column-members = Členové
ui-player_tracker-column-matches = Zápasy
ui-player_tracker-column-sightings = Spatření

## ui.player_tracker.period
ui-player_tracker-period-past_hour = Poslední hodina
ui-player_tracker-period-past_six_hours = Posledních 6 hodin
ui-player_tracker-period-past_day = Posledních 24 hodin
ui-player_tracker-period-past_week = Poslední týden
ui-player_tracker-period-past_month = Poslední měsíc
ui-player_tracker-period-all_time = Za celou dobu

## ui.twitch
ui-twitch-possible_name = Možné jméno na streamu: { $name }
ui-twitch-seen_minutes = Spatřen: { $minutes } minut po zahájení zápasu
ui-twitch-click_to_copy = Kliknutím zkopírujete
ui-twitch-copied = Zkopírováno { $name }
ui-twitch-history = Viděn v chatu Twitch v dřívějších bitvách jako { $logins }: { $count ->
    [one] { $count } bitva
    [few] { $count } bitvy
   *[other] { $count } bitev
}, naposledy { $last }.
ui-twitch-history_not_now = V chatu této bitvy nebyl viděn.

## ui.renderer
ui-renderer-preparing_export = Příprava exportu...
ui-renderer-encoding = Kódování
ui-renderer-muxing = Multiplexování

## ui.renderer.advantage
ui-renderer-advantage-breakdown = Rozpad výhody
ui-renderer-advantage-team_eliminated = Tým byl eliminován
ui-renderer-advantage-score_projection = Projekce skóre
ui-renderer-advantage-fleet_power = Síla flotily
ui-renderer-advantage-strategic_threat = Strategická hrozba
ui-renderer-advantage-total = Celkem
ui-renderer-advantage-hp_incomplete = Data HP/lodí neúplná. Zobrazeny pouze faktory skóre

## ui.renderer.player_card
ui-renderer-player_card-close = Zavřít
ui-renderer-pin-pin = Připnout zaměření
ui-renderer-pin-unpin = Odepnout zaměření
ui-renderer-player_card-empty = Pro tohoto hráče nebylo nic zaznamenáno.
ui-renderer-player_card-shows = Obsah karty
ui-renderer-player_card-events = Události
ui-renderer-player_card-build = Výbava
ui-renderer-player_card-build_missing = Výbava tohoto hráče nebyla zaznamenána.
ui-renderer-player_card-build_hidden = Výbavy nepřátel se zobrazí po sloučení se záznamem z jejich týmu.
ui-renderer-player_card-captain = Kapitán: { $name }
ui-renderer-aim-target = Míří na { $ship } ({ $player })
ui-renderer-aim-no_target = U bodu míření není žádná loď
ui-renderer-aim-locked = Zaměřeno
ui-renderer-aim-estimated = Odhadnuto z bodu míření
ui-renderer-aim-distance = Bod míření je { $km } km daleko
ui-renderer-player_event-consumable = Použito: { $consumable }
ui-renderer-player_event-support_sent = Odesláno { $consumable } pro { $ship } ({ $player })
ui-renderer-player_event-support_received = Přijato { $consumable } od { $ship } ({ $player })
ui-renderer-support-from = od { $ship } ({ $player })
ui-renderer-support-remaining = zbývá { $seconds } s
ui-renderer-support-no_limit = Bez časového limitu
ui-renderer-player_event-kill = Zničena { $ship } ({ $player })
ui-renderer-player_event-death = Zničena lodí { $ship } ({ $player })
ui-renderer-player_event-death_unattributed = Zničena
ui-renderer-player_event-heavy_damage = Ztraceno { $hp } HP ({ $percent } %)
ui-renderer-player_event-health_left = Zbývá { $left } / { $max } HP
ui-renderer-player_event-cap_entered = Vjel do { $cap }
ui-renderer-player_event-cap_captured = Obsadil { $cap }

## ui.renderer.context
ui-renderer-context-show_trail = Zobrazit stopu
ui-renderer-context-disable_other_trails = Zakázat všechny ostatní stopy
ui-renderer-context-ranges = Dostřely
ui-renderer-context-detection = Detekce
ui-renderer-context-main_battery = Hlavní baterie
ui-renderer-context-secondary = Sekundární
ui-renderer-context-torpedo = Torpédo
ui-renderer-context-radar = Radar
ui-renderer-context-hydro = Hydroakustika
ui-renderer-context-enable_all = Povolit vše
ui-renderer-context-disable_all = Zakázat vše
ui-renderer-context-disable_other_ranges = Zakázat všechny ostatní dostoely
ui-renderer-context-enable_all_ranges = Povolit dostoely všech lodí
ui-renderer-context-realtime_armor = Zobrazit pancíř v reálném čase
ui-renderer-context-show_events = Zobrazit události
ui-renderer-context-show_build = Zobrazit výbavu

## ui.renderer.controls
ui-renderer-controls-jump_to_start = Přeskočit na začátek
ui-renderer-controls-previous_event = Předchozí událost (Shift+Left)
ui-renderer-controls-back_10s = Zpět 10s (Left)
ui-renderer-controls-forward_10s = Vpřed 10s (Right)
ui-renderer-controls-next_event = Další událost (Shift+Right)
ui-renderer-controls-jump_to_end = Přeskočit na konec
ui-renderer-controls-speed = Rychlost přehrávání

## ui.renderer.settings
ui-renderer-settings-title = Nastavení zobrazení
ui-renderer-settings-ship_settings = Nastavení lodí
ui-renderer-settings-trail_settings = Nastavení stop
ui-renderer-settings-map_settings = Nastavení mapy
ui-renderer-settings-hud_settings = Nastavení HUD
ui-renderer-settings-self_ship_ranges = Vlastní dostoely lodi
ui-renderer-settings-hp_bars = Ukazatele HP
ui-renderer-settings-armament = Výzbroj
ui-renderer-settings-dead_ships = Zničené lodě
ui-renderer-settings-dead_ship_names = Názvy zničených lodí
ui-renderer-settings-player_names = Jména hráčů
ui-renderer-settings-ship_ranges = Dostřely lodí
ui-renderer-settings-ship_names = Názvy lodí
ui-renderer-settings-camera_direction = Směr věží
ui-renderer-settings-heat_trail = Tepelná stopa
ui-renderer-settings-speed_trails = Stopy rychlosti
ui-renderer-settings-dead_ship_trails = Stopy zničených lodí
ui-renderer-settings-buildings = Budovy
ui-renderer-settings-capture_points = Body obsazení
ui-renderer-settings-consumables = Spotřební materiál
ui-renderer-settings-submarine_surveillance = Podvodní sledování
ui-renderer-settings-submarine_status = Baterie a hloubka ponorek
ui-renderer-settings-pingers = Sonarové pulzy ponorek
ui-renderer-settings-planes = Letadla
ui-renderer-settings-smoke = Kouř
ui-renderer-settings-torpedoes = Torpéda
ui-renderer-settings-tracers = Světelné stopy
ui-renderer-settings-battle_result = Výsledek bitvy
ui-renderer-settings-buff_counters = Počítadla posílení
ui-renderer-settings-chat_label = Chat
ui-renderer-settings-kill_feed = Přehled zabití
ui-renderer-settings-score_label = Skóre
ui-renderer-settings-score_timers = Časovače skóre
ui-renderer-settings-animations = Animace
ui-renderer-settings-team_advantage = Výhoda týmu
ui-renderer-settings-team_rosters = Sestavy týmů
ui-renderer-settings-stats_panel = Panel statistik
ui-renderer-settings-timer = Časovač
ui-renderer-settings-export_settings = Nastavení exportu
ui-renderer-settings-prefer_cpu = Preferovat kodér CPU
ui-renderer-settings-prefer_cpu_tooltip = Použít softwarový (CPU) kodér místo GPU pro export videa
ui-renderer-settings-include_pre_battle = Zahrnout fázi před bitvou
ui-renderer-settings-include_pre_battle_tooltip = Zahrnout do exportovaného videa nasazení lodí a odpočet před začátkem bitvy
ui-renderer-settings-export_timing = Časování videa
ui-renderer-settings-export_timing_length = Přizpůsobit délce
ui-renderer-settings-export_timing_speed = Rychlost
ui-renderer-settings-export_timing_result_speed = Přehraje se zhruba { $speed }x rychleji
ui-renderer-settings-export_timing_result_length = Video trvá { $length }
ui-renderer-settings-codec = Kodek
ui-renderer-settings-codec_auto = Automaticky
ui-renderer-settings-save_defaults = Uložit jako výchozí
ui-renderer-settings-save_defaults_done = Uloženo jako výchozí nastavení přehrávače
ui-renderer-settings-save_defaults_failed = Výchozí nastavení nelze uložit
ui-renderer-settings-event_timeline = Časová osa událostí

## ui.unpacker
ui-unpacker-assets_bin = Assets.bin
ui-unpacker-loading_assets = Načítání assets.bin...
ui-unpacker-load_failed = Nepodařilo se načíst: { $error }
ui-no_game_dir-title = Adresář hry není nastaven
ui-no_game_dir-choose = Vybrat adresář hry
ui-no_game_dir-unpacker = Nastavte adresář World of Warships, abyste mohli procházet jeho soubory.
ui-no_game_dir-ships = Nastavte adresář World of Warships, aby se načetly lodě.
ui-unpacker-no_game_data = Herní data nejsou načtena. Nastavte adresář World of Warships v Nastavení.
ui-unpacker-filter_files = Filtrovat soubory...
ui-unpacker-search_in_files = Hledat v souborech
ui-unpacker-search_hint = Hledat v souborech...
ui-unpacker-path_filter_hint = Filtr cesty (např. *.xml)
ui-unpacker-queue_all_files = Zařadit všechny soubory
ui-unpacker-view_as_json = Zobrazit jako JSON
ui-unpacker-extract_as_json = Extrahovat jako JSON
ui-unpacker-view_contents = Zobrazit obsah
ui-unpacker-version = Verze:
ui-unpacker-decode_prototypes = Dekódovat prototypy jako JSON
ui-unpacker-decode_prototypes_tooltip = Dekódovat podporované prototypy Assets.bin (.visual, .model, .mfm) do JSON při extrakci
ui-unpacker-extraction_queue = Fronta extrakce
ui-unpacker-collapse_folders = Sbalit strom složek
ui-unpacker-expand_folders = Rozbalit strom složek
ui-unpacker-clear_all = Vymazat vše
ui-unpacker-browse = Procházet
ui-unpacker-output_dir_hint = Výstupní adresář...
ui-unpacker-remove_from_queue = Odebrat z fronty
ui-unpacker-queue_folder = Zařadit celou složku
ui-unpacker-queue_file = Přidat soubor do fronty
ui-unpacker-extraction_output = Extrahovat do
ui-unpacker-queue_empty = Zaškrtnutím souboru nebo složky ve výpisu ji přidáte do fronty
ui-unpacker-packages = Balíčky
ui-unpacker-item_count = { $count ->
    [one] { $count } položka
    [few] { $count } položky
   *[other] { $count } položek
}
ui-unpacker-search_title = Hledání: { $query }
ui-unpacker-search_in = v { $source }
ui-unpacker-image_decode_failed = Obrázek nelze dekódovat: { $reason }
ui-unpacker-find = Najít
ui-unpacker-find_previous = Předchozí shoda
ui-unpacker-find_next = Další shoda
ui-unpacker-find_close = Zavřít hledání
ui-unpacker-find_count = { $current } z { $total }
ui-unpacker-find_none = Žádné shody
ui-unpacker-find_match_case = Rozlišovat velikost písmen
ui-unpacker-queue = Fronta
ui-unpacker-reveal_in_tree = Zobrazit ve stromu balíčků
ui-unpacker-hit_offset = na pozici { $offset }
ui-unpacker-queued_count = Ve frontě: { $count }
ui-unpacker-counting_files = Počítání souborů...
ui-unpacker-extracting = Extrahování { $done } z { $total }
ui-unpacker-extract_failed = Extrakce selhala: { $reason }
ui-unpacker-extracted = { $count ->
    [one] Extrahován { $count } soubor
    [few] Extrahovány { $count } soubory
   *[other] Extrahováno { $count } souborů
}
ui-unpacker-cancelled = Zrušeno po { $count ->
    [one] { $count } souboru
    [few] { $count } souborech
   *[other] { $count } souborech
}
ui-unpacker-extract = { $count ->
    [0] Extrahovat
    [one] Extrahovat { $count } položku
    [few] Extrahovat { $count } položky
   *[other] Extrahovat { $count } položek
}
ui-unpacker-choose_directory = Nejprve vyberte adresář pro extrakci
ui-unpacker-dump_parameters = Exportovat GameParams
ui-unpacker-dump_parameters_tooltip = Exportovat GameParams.data tohoto buildu
ui-unpacker-load_a_build = Nejprve načtěte build
ui-unpacker-parameters_written = Parametry zapsány
ui-unpacker-save_parameters_title = Uložit herní parametry
ui-unpacker-prototype_written = Prototyp zapsán
ui-unpacker-whole_tree = Celý strom
ui-unpacker-base_only = Pouze základní parametry

## ui.unpacker.column
ui-unpacker-column-name = Název
ui-unpacker-column-size = Velikost
ui-unpacker-column-type_col = Typ

## ui.armor
ui-armor-load_settings = Načtěte herní data v Nastavení pro použití Prohlížeče pancíře.
ui-armor-load_failed = Nepodařilo se načíst data lodi: { $error }
ui-armor-empty = Prázdné
ui-armor-mirror_cameras = Zrcadlové kamery
ui-armor-sync_options = Synchronizovat možnosti
ui-armor-show_armor_by_default = Ve výchozím stavu zobrazit pancíř
ui-armor-sync_tooltip = Udržovat viditelnost pancíře/trupu a překryvy zobrazení (střed lodi, vodní čára, kruhy kamery) synchronizované ve všech panelech
ui-armor-common_settings = Společná nastavení
ui-armor-tier_filter = Úrovně { $lowest } až { $highest }
ui-armor-fortifications = Opevnění
ui-armor-show_hidden_ships = Zobrazit skryté lodě
ui-armor-show_hidden_ships_tooltip = Uvést i lodě, které seznam vynechává, například klanové zápůjčky
ui-armor-compare_split = Porovnat v novém panelu
ui-armor-open_in_new_tab = Otevřít v nové kartě
ui-armor-export_model = Exportovat model lodi
ui-armor-export_disclaimer = Tyto 3D modely a textury jsou duševním vlastnictvím Wargaming a jakékoli použití těchto modelů by mělo být v souladu s místními zákony.
ui-armor-export_button = Exportovat
ui-armor-hull_toggle = Trup
ui-armor-splash_tooltip = Přepnout viditelnost zóny rozstřiku
ui-armor-show_hidden = Zobrazit skryté
ui-armor-show_hidden_tooltip = Přepnout viditelnost (pravděpodobně) skrytých panelů
ui-armor-gaps = Mezery
ui-armor-gaps_tooltip = Zvýraznit hraniční hrany, kde se pancířové panely nespojují (potenciální mezery)
ui-armor-display = Zobrazení
ui-armor-marker_opacity = Průhlednost značek
ui-armor-export_tooltip = Exportovat model lodi do souboru OBJ
ui-armor-pen_check = Kontrola průniku
ui-armor-trajectory = Trajektorie
ui-armor-trajectory_range = Vzdálenost
ui-armor-trajectory_clear = Vymazat vše
ui-armor-arc_heading = Dráha { $number }
ui-armor-arc_summary = { $hits ->
    [one] { $hits } zásah
    [few] { $hits } zásahy
   *[other] { $hits } zásahů
}, { $armor } mm na { $range } km
ui-armor-arc_delete = Smazat tuto dráhu
ui-armor-arc_isolate_plates = Izolovat pláty
ui-armor-arc_isolate_plates_tooltip = Zobrazit pouze pancéřové pláty, které tato dráha protnula
ui-armor-arc_isolate_zones = Izolovat zóny
ui-armor-arc_isolate_zones_tooltip = Zobrazit všechny části pancéřových zón, do kterých tato dráha vstoupila
ui-armor-arc_simulation_caveat = Tato simulace vychází z dat získaných zpětnou analýzou a nemusí odpovídat tomu, jak hra počítá balistiku.
ui-armor-arc_no_shell = Není zvolena žádná střela; protnuté pláty jsou zobrazeny bez ní
ui-armor-arc_detonated_in = Exploduje uvnitř: { $zone }
ui-armor-arc_detonated_past_armor = Exploduje za veškerým pancířem
ui-armor-arc_ricochet = Odražení na { $plate }
ui-armor-arc_shatter = Roztříštění na { $plate }
ui-armor-arc_stopped = Zastavena na { $plate }
ui-armor-arc_overpen = Průstřel skrz
ui-armor-arc_overpen_unarmed = Průstřel skrz (roznětka se neaktivovala)
ui-armor-arc_plate_unknown = nezaznamenaném plátu
ui-armor-angle_good = pod 30 deg
ui-armor-angle_mid = 30 až 45 deg
ui-armor-angle_bad = nad 45 deg
ui-armor-trajectory_ship = Loď:
ui-armor-trajectory_select_ship = Vybrat loď
ui-armor-trajectory_ship_tooltip = Vyberte loď, jejíž střela se použije pro trajektorii
ui-armor-trajectory_no_ship = Přidejte loď v sekci Lodě, abyste mohli vrhat trajektorie
ui-armor-trajectory_shell = Střela:
ui-armor-trajectory_select_shell = Vybrat střelu
ui-armor-trajectory_shell_tooltip = Vyberte střelu použitou pro simulaci trajektorie
ui-armor-continue_ricochet = Pokračovat po odrazu
ui-armor-splash_mode = Rozstřik
ui-armor-splash_no_data = Žádná data o rozstřiku pro tuto loď
ui-armor-splash_no_shells = Přidejte loď se střelami HE/SAP do seznamu porovnání
ui-armor-splash_tooltip_mode = Klikněte na pancíř pro vizualizaci objemu poškození rozstřiku HE
ui-armor-select_ship = Vyberte loď ze seznamu
ui-armor-all_btn = Vše
ui-armor-none_btn = Nic
ui-armor-opaque = Neprůhledný
ui-armor-upgrade = Vylepšení:
ui-armor-camo_none = Základní (žádná)
ui-armor-camo_group_universal = Univerzální kamufláže
ui-armor-camo_group_expendable = Spotřební kamufláže
ui-armor-camo_group_other = Ostatní kamufláže
ui-armor-show_armor_thickness = Zobrazit legendu tloušťky pancíře
ui-armor-plate_edges = Hrany panelů
ui-armor-waterline = Vodní čára
ui-armor-camera_rings = Kruhy kamery
ui-armor-realtime_readout = { $health } HP  -  { $hits ->
    [one] { $hits } zásah
    [few] { $hits } zásahy
   *[other] { $hits } zásahů
}
ui-armor-show_camera_rings = Zobrazit kruhy kamery
ui-armor-camera_fov = Zorné pole kamery
ui-armor-camera_height = Výška kamery
ui-armor-show_camera_zoom_path = Zobrazit dráhu přiblížení
ui-armor-zoom_path_regular_fov = Běžné zorné pole
ui-armor-zoom_path_max_fov = Maximální zorné pole
ui-armor-camera_perspective = Perspektiva kamery
ui-armor-perspective_fov = Zorné pole pohledu
ui-armor-perspective_projection = Projekce
ui-armor-perspective_proj_game = Herní
ui-armor-perspective_proj_center = Přes střed
ui-armor-ship_center = Střed lodi
ui-armor-grid = Mřížka
ui-armor-length_marks = Délkové značky
ui-armor-length_readout = Délka { $length }, šířka { $beam }
ui-armor-length_metres = { $value } m
ui-armor-length_centimetres = { $value } cm
ui-armor-filter_options = Filtrovat možnosti...
ui-armor-filter_zones = Filtrovat zóny...
ui-armor-filter_parts = Filtrovat části...
ui-armor-tree_matches = Shody: { $count }
ui-armor-tree_no_matches = Žádné shody
ui-armor-no_matching_options = Filtru neodpovídají žádné možnosti
ui-armor-opacity = Průhlednost
ui-armor-opaque_hull = Neprůhledný trup
ui-armor-lighting = Osvětlení trupu
ui-armor-lighting_enabled = Povolit osvětlení
ui-armor-lighting_preset_ingame = Ve hře
ui-armor-lighting_preset_flat = Ploché
ui-armor-lighting_preset_studio = Studio
ui-armor-lighting_flat = Ploché (ambientní)
ui-armor-lighting_intensity = Intenzita světla
ui-armor-lighting_azimuth = Azimut světla
ui-armor-lighting_elevation = Výška světla
ui-armor-lighting_rim = Lemové světlo
ui-armor-lighting_specular = Odlesk
ui-armor-lighting_shininess = Lesklost
ui-armor-lighting_key_color = Barva hlavního světla
ui-armor-lighting_ambient_color = Ambientní barva
ui-armor-zero_mm_plates = Panely 0 mm
ui-armor-armor_opacity = Průhlednost pancíře
ui-armor-ballistic_disclaimer = Balistické výsledky jsou založeny na reverzním inženýrství/odhadech fungování simulace
ui-armor-roll = Náklon
ui-armor-section = Řez
ui-armor-reset_plates = Obnovit panely
ui-armor-armor_options = Pancíř
ui-armor-no_ship_loaded = Není načtena žádná loď
ui-armor-lod = LOD:
ui-armor-lod_highest = 0 (nejvyšší)
ui-armor-camouflage = Kamufláž
ui-armor-ships = Lodě
ui-armor-compare = Porovnat
ui-armor-compare_tooltip = Otevřít nový panel pro porovnání, nebo klikněte pravým tlačítkem na loď pro její porovnání
ui-armor-mirror_cameras_tooltip = Pohybovat kamerami všech panelů společně
ui-armor-show_armor_by_default_tooltip = Otevírat modely se zobrazeným pancířem místo trupu
ui-armor-xray_highlight = Rentgenové zvýraznění při najetí v zobrazení
ui-armor-xray_always = Vždy
ui-armor-xray_while_held = Při držení { $key }
ui-armor-xray_off = Vypnuto
ui-armor-stack_panes = Panely pod sebou
ui-armor-stack_panes_tooltip = Rozložit panely porovnání pod sebe místo vedle sebe
ui-armor-viewports = Zobrazení
ui-armor-options_panel = Panel možností
ui-armor-options_pane = Panel { $number } z { $count }
ui-armor-splash_boxes = Oblasti rozstřiku
ui-armor-cast_here_hint = Podržte { $key } a kliknutím sem vystřelíte střelu
ui-armor-trajectory_next_cast = Další výstřel
ui-armor-arc_pick_hint = Kliknutím na značku upravíte její dráhu.
ui-armor-arc_marker_tooltip = Dráha { $number }. Kliknutím ji upravíte. Pravým kliknutím ji odstraníte.
ui-armor-zone_toggle_tooltip = Zobrazí nebo skryje všechny pláty v této zóně. Podržením { $key } zobrazíte pouze tuto zónu.
ui-armor-mode_solo_zone = pouze zóna
ui-armor-mode_cast_trajectory = vystřelit dráhu
ui-armor-loading_catalog = Načítání katalogu lodí...
ui-armor-legend_collapse = Sbalit
ui-armor-legend_hide = Skrýt legendu
ui-armor-armor_thickness_title = Tloušťka pancíře
ui-armor-initializing = Inicializace 3D zobrazení...
ui-armor-init_failed = Inicializace zobrazení pancíře selhala: { $reason }
ui-armor-loading_named_ship = Načítání { $ship }...
ui-armor-options = Možnosti

## ui.armor.compass
ui-armor-compass-north = S
ui-armor-compass-east = V
ui-armor-compass-south = J
ui-armor-compass-west = Z

## ui.armor.realtime
ui-armor-realtime-incoming_fire = Příchozí palba
ui-armor-realtime-attacker_filter = Filtr útočníků
ui-armor-realtime-all_enemies = Všichni nepřátelé
ui-armor-realtime-show_secondaries = Zobrazit sekundární výzbroj
ui-armor-realtime-seek_to_salvo = Přejít na salvu
ui-armor-realtime-no_data = Data o střelách již nejsou dostupná
ui-armor-realtime-sim_agrees = Simulace souhlasí
ui-armor-realtime-sim_unchecked = { $count ->
    [one] { $count } střelu nelze simulovat
    [few] { $count } střely nelze simulovat
   *[other] { $count } střel nelze simulovat
}
ui-armor-realtime-sim_rng_zone = Náhodná zóna ({ $angle } deg v rozsahu { $from }-{ $to })
ui-armor-realtime-sim_disagrees = Simulace: { $sim } / Server: { $server }
ui-armor-realtime-no_armor_hit = Žádné zásahy pancíře
ui-armor-realtime-tracked = Sledováno { $salvos ->
    [one] { $salvos } salva
    [few] { $salvos } salvy
   *[other] { $salvos } salv
}, { $shells ->
    [one] { $shells } střela
    [few] { $shells } střely
   *[other] { $shells } střel
}
ui-armor-realtime-nothing_landed = Na tuto loď zatím nic nedopadlo
ui-armor-realtime-shells = { $count }x
ui-armor-realtime-salvo_shell = { $caliber } mm { $shell }
ui-armor-realtime-salvo_range = { $km } km
ui-armor-realtime-unknown_attacker = Loď { $id }
ui-armor-realtime-server_outcome = Server: { $outcome }
ui-armor-realtime-not_cast = Tento granát nelze sledovat trupem: jeho let nebo poloha lodi nebyly zaznamenány
ui-armor-realtime-pick_hint = Klepnutím na salvu nebo granát jej sledujete trupem

## ui.armor.plates
ui-armor-plates-heading = Zasažené pláty ({ $count })
ui-armor-plates-arrival = { $velocity } m/s při dopadu, { $time } s letu, pád pod úhlem { $fall } deg
ui-armor-plates-overmatch = Overmatch: průbojnost { $penetration } mm při { $velocity } m/s
ui-armor-plates-penetrated = Probíjí: { $penetration } mm proti { $effective } mm efektivně při { $velocity } m/s
ui-armor-plates-ricochet = Odraz při { $angle } deg
ui-armor-plates-shatter = Roztříští se: { $penetration } mm proti { $effective } mm efektivně
ui-armor-plates-fuse_armed = Zapalovač aktivován
ui-armor-plates-detonation = Exploduje uvnitř { $zone }, { $distance } m za plátem #{ $number }
ui-armor-plates-detonation_past_armor = Exploduje za veškerým pancířem, { $distance } m za plátem #{ $number }
ui-armor-plates-flat_penetrates = { $ammo } probíjí: { $penetration } mm proti { $thickness } mm
ui-armor-plates-flat_shatters = { $ammo } se roztříští: { $penetration } mm proti { $thickness } mm
ui-armor-plates-server_angle = server { $angle } deg

## advantage
advantage-absolute = Absolutní
advantage-strong = Silná
advantage-moderate = Střední
advantage-weak = Slabá
renderer-roster-allies = Spojenci
renderer-roster-enemies = Nepřátelé
renderer-roster-alive = { $alive } / { $total } naživu
renderer-roster-ping = PING { $hits }

## ui.search
ui-search-edit_value = Upravit hodnotu
ui-search-add_filter = Přidat filtr
ui-search-pill_select = Vybrat
ui-search-pill_deselect = Zrušit výběr
ui-search-pill_group_all = Seskupit pomocí a
ui-search-pill_group_any = Seskupit pomocí nebo
ui-search-pill_ungroup = Zrušit seskupení
ui-search-pill_negate = Negovat
ui-search-pill_flip_connector = Přepnout a/nebo
ui-search-pill_delete = Smazat
ui-search-invalid_value = Neplatná hodnota filtru. Opravte ji, nebo stiskněte Escape pro zrušení.
ui-search-bar-context_value = Hodnota
ui-search-bar-context_preset = Předvolba
ui-search-bar-context_match = Zápas
ui-search-bar-context_roster = Soupiska
ui-search-bar-clear_selection = Zrušit výběr
ui-search-match_count_truncated = { $count }+ zápasů
ui-search-outcome_win = Výhra
ui-search-outcome_loss = Prohra
ui-search-outcome_draw = Remíza
ui-search-outcome_unknown = Neznámý
ui-search-bool_true = ano
ui-search-bool_false = ne
ui-search-match_count = { $count ->
    [one] { $count } zápas
    [few] { $count } zápasy
   *[other] { $count } zápasů
}
ui-search-row_actions_hint = Akce záznamu (nebo klikněte pravým tlačítkem na řádek)
ui-search-looking_up_values = Vyhledávání hodnot...
ui-search-type_a_query = Zadejte dotaz a stiskněte Enter
ui-search-parse_failed = Dotaz nelze zpracovat: { $reason }
ui-search-searching = Hledání...
ui-search-failed = Hledání selhalo: { $reason }
ui-search-no_matches = Žádné shody
ui-search-game_mode_gap_hint = { $count ->
    [one] U { $count } indexovaného zápasu není zaznamenán herní režim. Doplníte jej volbou Znovu indexovat všechny záznamy v Nastavení.
    [few] U { $count } indexovaných zápasů není zaznamenán herní režim. Doplníte je volbou Znovu indexovat všechny záznamy v Nastavení.
   *[other] U { $count } indexovaných zápasů není zaznamenán herní režim. Doplníte je volbou Znovu indexovat všechny záznamy v Nastavení.
}
ui-search-open_missing = Soubor záznamu už neexistuje
ui-search-free_text = obsahuje "{ $text }"
ui-search-quant_any = kdokoli
ui-search-quant_none = nikdo
ui-search-quant_ge = { $n } nebo více
ui-search-quant_eq = přesně { $n }
ui-search-quant_le = nejvýše { $n }
ui-search-quant_gt = více než { $n }
ui-search-quant_lt = méně než { $n }
ui-search-quant_ne = ne { $n }
ui-search-scope_self = U mě
ui-search-scope_ally = U spojence
ui-search-scope_enemy = U nepřítele
ui-search-scope_div = V mé divizi

## ui.search.suggest
ui-search-suggest-preset_divmate_test_ship = Někdo v mé divizi hrál testovací loď
ui-search-suggest-preset_no_enemy_cv = Žádná nepřátelská letadlová loď
ui-search-suggest-preset_all_enemies_died = Všichni nepřátelé byli zničeni
ui-search-suggest-preset_high_damage_enemies = 3 a více nepřátel přes 100k
ui-search-suggest-preset_stream_sniper = Obsahuje stream snipera
ui-search-suggest-preset_i_survived = Přežil jsem
ui-search-suggest-preset_i_disconnected = Odpojil jsem se
ui-search-suggest-my_damage = Moje poškození
ui-search-suggest-enemy_ship = Nepřátelská loď
ui-search-suggest-allied_ship = Spojenecká loď
ui-search-suggest-player_in_match = Hráč byl v zápase
ui-search-suggest-someone_in_division = Někdo v mé divizi
ui-search-suggest-scope_self = U mě
ui-search-suggest-scope_ally = U spojence
ui-search-suggest-scope_enemy = U nepřítele
ui-search-suggest-scope_division = V mé divizi
ui-search-suggest-scope_anyone = U kohokoli

## ui.search.field
ui-search-field-outcome = Výsledek
ui-search-field-map = Mapa
ui-search-field-class = Třída
ui-search-field-tier = Úroveň
ui-search-field-date = Datum
ui-search-field-player_present = Hráč
ui-search-field-group = Skupina záznamů
ui-search-field-stat_damage = Poškození
ui-search-field-stat_kills = Zabití
ui-search-field-stat_spotting = Pozorování
ui-search-field-stat_potential = Potenciální poškození
ui-search-field-stat_received = Obdržené poškození
ui-search-field-stat_planes_killed = Sestřelená letadla
ui-search-field-stat_anti_air_damage = Protiletadlové poškození
ui-search-field-stat_pr = PR
ui-search-field-rating = Hodnocení
ui-search-field-stat_survived = Přežil
ui-search-field-stat_disconnected = Odpojen
ui-search-field-game_type = Typ hry
ui-search-field-game_mode = Herní režim
ui-search-field-match_group = Skupina zápasu
ui-search-field-build = Build
ui-search-field-results_available = Výsledky k dispozici
ui-search-field-relation = Vztah
ui-search-field-division = Divize
ui-search-field-name = Jméno
ui-search-field-clan = Klan
ui-search-field-realm = Server
ui-search-field-ship = Loď
ui-search-field-ship_index = Index lodi
ui-search-field-nation = Národ
ui-search-field-test_ship = Testovací loď
ui-search-field-base_credits = Základní kredity
ui-search-field-gross_credits = Získané kredity
ui-search-field-battle_cost = Cena bitvy
ui-search-field-net_credits = Čisté kredity
ui-search-field-ship_xp = XP lodi
ui-search-field-free_xp = Volné XP
ui-search-field-stream_sniper = Stream sniper
ui-search-field-sniper_login = Twitch login snipera

## ui.search.op
ui-search-op-contains = obsahuje
ui-search-op-equals = rovná se
ui-search-op-not_equals = nerovná se
ui-search-op-eq = =
ui-search-op-ne = !=
ui-search-op-gt = >
ui-search-op-ge = >=
ui-search-op-lt = <
ui-search-op-le = <=
ui-search-op-is = je
ui-search-op-is_not = není
ui-search-op-is_set = je nastaveno
ui-search-op-is_not_set = není nastaveno

## ui.search.value
ui-search-value-relation_self = Já
ui-search-value-relation_ally = Spojenec
ui-search-value-relation_enemy = Nepřítel
ui-search-value-division_mine = Moje
ui-search-value-division_any = Libovolná
ui-search-value-division_none = Žádná
ui-search-value-class_air_carrier = Letadlová loď
ui-search-value-class_battleship = Bitevní loď
ui-search-value-class_cruiser = Křižník
ui-search-value-class_destroyer = Torpédoborec
ui-search-value-class_submarine = Ponorka
ui-search-value-class_auxiliary = Pomocná loď
ui-search-value-rating_bad = Špatné
ui-search-value-rating_below_average = Podprůměrné
ui-search-value-rating_average = Průměrné
ui-search-value-rating_good = Dobré
ui-search-value-rating_very_good = Velmi dobré
ui-search-value-rating_great = Skvělé
ui-search-value-rating_unicum = Unicum
ui-search-value-rating_super_unicum = Super Unicum
ui-search-value-game_mode_test = Testovací
ui-search-value-game_mode_standard = Standardní
ui-search-value-game_mode_singlebase = Jedna základna
ui-search-value-game_mode_domination = Nadvláda
ui-search-value-game_mode_tutorial = Výcvik
ui-search-value-game_mode_megabase = Velká základna
ui-search-value-game_mode_forts = Pevnosti
ui-search-value-game_mode_standard_domination = Standardní nadvláda
ui-search-value-game_mode_epicenter = Epicentrum
ui-search-value-game_mode_assault_defense = Přepad a obrana
ui-search-value-game_mode_pve = PVE
ui-search-value-game_mode_arms_race = Zbrojní závod
ui-search-value-game_mode_epicenter_ring = Prstenec epicentra
ui-search-value-game_mode_anti_standard = Obrácený standard
ui-search-value-game_mode_attack_defense = Útok a obrana
ui-search-value-game_mode_torpedo_beat = Torpédový rytmus
ui-search-value-game_mode_team_battle_royale = Týmová battle royale
ui-search-value-game_mode_escape_to_portal = Útěk k portálu
ui-search-value-game_mode_domination_asymm = Nadvláda (asym.)
ui-search-value-game_mode_key_battle = Klíčová bitva
ui-search-value-game_mode_portal_2021 = Portál 2021
ui-search-value-game_mode_team_battle_royale_2021 = Týmová battle royale 2021
ui-search-value-game_mode_convoy_event = Konvoj (událost)
ui-search-value-game_mode_convoy_airship = Konvoj se vzducholodí
ui-search-value-game_mode_two_teams_battle_royale = Battle royale dvou týmů
ui-search-value-game_mode_pinata_event = Piňata (událost)
ui-search-value-game_mode_respawns = Oživování
ui-search-value-game_mode_respawns_sectors = Oživování v sektorech

## ui.search.column
ui-search-column-date = Datum
ui-search-column-map = Mapa
ui-search-column-mode = Režim
ui-search-column-ship = Vaše loď
ui-search-column-result = Výsledek
ui-search-column-damage = Poškození
ui-search-column-kills = Zabití
ui-search-column-pr = PR
ui-search-column-mc = MC

## ui.settings.index
ui-settings-index-heading = Index záznamů
ui-settings-index-description = Prohledávatelný záznam o každém záznamu ve vašem adresáři
ui-settings-index-build = Vytvořit index
ui-settings-index-rebuild = Znovu indexovat vše
ui-settings-index-rebuild_hint = Znovu přečte každý záznam kvůli řádkům, které starší zpracování načetlo chybně. Vytvořit index čte jen to, co chybí.
ui-settings-index-progress = Přečteno { $done } z { $total }, { $failed } nelze přečíst
ui-settings-index-progress_skipped = Přečteno { $done } z { $total }, { $skipped } již v indexu, { $failed } nelze přečíst
ui-settings-index-built = { $indexed ->
    [one] Indexován { $indexed } záznam
    [few] Indexovány { $indexed } záznamy
   *[other] Indexováno { $indexed } záznamů
}, { $failed } nelze přečíst
ui-settings-index-built_with_skipped = { $indexed ->
    [one] Indexován { $indexed } záznam
    [few] Indexovány { $indexed } záznamy
   *[other] Indexováno { $indexed } záznamů
}, { $skipped ->
    [one] { $skipped } již byl v indexu
    [few] { $skipped } již byly v indexu
   *[other] { $skipped } již bylo v indexu
}, { $failed } nelze přečíst

## ui.settings
ui-settings-loading = Načítání nastavení...
ui-settings-load_failed = Nepodařilo se načíst nastavení
ui-settings-not_set = (nenastaveno)

## ui.settings.panel
ui-settings-panel-mcp = Server MCP
ui-settings-panel-local_api = Místní API
ui-settings-panel-open = Otevřít nastavení
ui-settings-panel-search_placeholder = Hledat v nastavení
ui-settings-panel-count = { $count } nastavení
ui-settings-panel-no_matches = Hledání neodpovídá žádné nastavení
ui-settings-panel-close = Zavřít nastavení
ui-settings-panel-in_error = { $name }: nastavení vyžaduje pozornost
ui-settings-panel-general = Obecné
ui-settings-panel-appearance = Vzhled
ui-settings-panel-game = World of Warships
ui-settings-panel-replays = Záznamy
ui-settings-panel-collaboration = Spolupráce
ui-settings-panel-twitch = Twitch
ui-settings-panel-renderer = Přehrávač záznamů
ui-settings-panel-language_description = Jazyk rozhraní
ui-settings-panel-data_sharing_description = Co se po hodnocených a náhodných bitvách odesílá na ShipBuilds.com
ui-settings-panel-code_integrity_description = Zda se do této aplikace smí načíst kód, který Microsoft nepodepsal
ui-settings-panel-check_for_updates_description = Při každém spuštění aplikace hledat novější verzi
ui-settings-panel-data_folder = Složka dat aplikace
ui-settings-panel-theme_description = Barvy rozhraní. Najetím na volbu zobrazíte náhled.
ui-settings-panel-zoom_description = Velikost veškerého textu a ovládacích prvků
ui-settings-panel-zoom = Přiblížení
ui-settings-panel-zoom_shortcuts = { $zoom_in } přiblíží, { $zoom_out } oddálí, { $reset } vrátí na 1x
ui-settings-panel-zoom_changed = Přiblížení: { $factor }x
ui-settings-panel-cache_directory = Adresář mezipaměti
ui-settings-panel-cache_directory_description = Kde jsou uložena sestavení v mezipaměti
ui-settings-panel-cached_builds = Sestavení v mezipaměti
ui-settings-panel-current_path_description = Naposledy otevřený soubor záznamu
ui-settings-panel-show_damage_dealt_bar_description = Vykreslit pruh typů poškození pod způsobeným poškozením v tabulce hráčů záznamu
ui-settings-panel-show_damage_received_bar_description = Vykreslit pruh typů poškození pod přijatým poškozením v tabulce hráčů záznamu
ui-settings-panel-show_nation_flags_description = Vykreslit vlajku národa každé lodi v tabulce hráčů záznamu
ui-settings-panel-auto_export_description = Zapsat data každé bitvy do souboru ve zvoleném formátu a adresáři
ui-settings-panel-display_name_description = Jméno, které vidí ostatní v relaci
ui-settings-panel-get_token_description = Otevřít přihlašovací stránku, která vydá token pro chat
ui-settings-panel-token = Přihlašovací token
ui-settings-panel-monitored_channel_description = Sledovaný kanál. Ponechte prázdné pro sledování vlastního.
ui-settings-panel-armor_defaults = Uložené výchozí hodnoty

## ui.settings.licenses
ui-settings-licenses-title = O aplikaci a licence
ui-settings-licenses-back = Zpět na nastavení
ui-settings-licenses-third_party_intro = Tato aplikace obsahuje níže uvedené komponenty třetích stran. Vyberte položku pro zobrazení balíčků, které ji používají, a úplného textu licence.

## ui.settings.armor
ui-settings-armor-no_defaults = (žádné uložené výchozí hodnoty)
ui-settings-armor-xray_highlight_description = Kdy je zvýraznění části pod kurzorem vidět skrz to, co je před ní
ui-settings-armor-display_defaults = Výchozí zobrazení
ui-settings-armor-display_defaults_description = S čím se otevře nový panel Prohlížeče modelů. Změny v Prohlížeči modelů se ukládají sem.
ui-settings-armor-opacity_defaults = Výchozí průhlednost
ui-settings-armor-opacity_defaults_description = Průhlednost pancíře a vodní čáry, se kterou se otevře nový panel Prohlížeče modelů
ui-settings-armor-lighting_defaults_description = Zda nový panel Prohlížeče modelů osvětluje trup a z jaké předvolby osvětlení začíná
ui-settings-armor-hull_all_visible = Zobrazit celý trup
ui-settings-armor-armor_all_visible = Zobrazit celý pancíř
ui-settings-armor-waterline_opacity = Průhlednost vodní čáry

## ui.app
ui-app-status_cache_checking = Kontrola mezipaměti herních dat
ui-app-status_cache_validating = Ověřování mezipaměti herních dat
ui-app-status_cache_downloading = Stahování herních dat
ui-app-status_cache_planning = Zjišťování, jaká herní data jsou publikována
ui-app-drop_to_load = Pusťte pro načtení { $file }
ui-app-drop_to_list = Pusťte pro zobrazení záznamů ve složce { $folder }
ui-app-drop_to_list_replays = Pusťte pro zobrazení { $count ->
    [one] { $count } záznamu
    [few] { $count } záznamů
   *[other] { $count } záznamů
}
ui-app-drop_to_list_folders = Pusťte pro zobrazení záznamů { $count ->
    [one] v { $count } složce
    [few] ve { $count } složkách
   *[other] v { $count } složkách
}
ui-app-drop_to_open_and_list = Pusťte pro otevření { $file } a zobrazení záznamů v { $folders }
ui-app-drop_to_list_replays_and_folders = Pusťte pro zobrazení { $count ->
    [one] { $count } záznamu
    [few] { $count } záznamů
   *[other] { $count } záznamů
} a záznamů { $folders }
ui-app-drop_folder_count = { $count ->
    [one] v { $count } složce
    [few] ve { $count } složkách
   *[other] v { $count } složkách
}
ui-app-reading_replay = Načítání { $replay }
ui-app-reading_replays = Načítání { $count ->
    [one] { $count } záznamu
    [few] { $count } záznamů
   *[other] { $count } záznamů
}
ui-app-status_constants_generating = Aktualizace herních konstant pro { $version }
ui-app-worker_constants = Proces herních konstant
ui-app-worker_live_match = Sledování bitvy
ui-app-worker_replay_loader = Načítání záznamů
ui-app-worker_restarting = { $worker }: zastaveno, probíhá restart
ui-app-worker_stalled = { $worker }: neodpovídá
ui-app-worker_stopped = { $worker }: zastaveno
ui-app-status_indexing = Indexování záznamů
ui-app-status_of = { $done } z { $total }
ui-app-status_tasks = { $count ->
    [one] Běží { $count } úloha
    [few] Běží { $count } úlohy
   *[other] Běží { $count } úloh
}
ui-app-status_show_panel = Zobrazit panel: { $panel }
ui-app-status_hide_panel = Skrýt panel: { $panel }
ui-app-panel_left = Vlevo
ui-app-panel_right = Vpravo
ui-app-panel_bottom = Dole
ui-app-debug_build = Ladicí build

## ui.palette
ui-palette-title = Příkazy
ui-palette-placeholder = Zadejte příkaz nebo hledaný výraz...
ui-palette-go_to = Přejít na: { $tab }
ui-palette-advanced_search = Pokročilé hledání...
ui-palette-set_theme = Motiv: { $theme }
ui-palette-games_i_died_in = Bitvy, ve kterých jsem byl zničen
ui-palette-games_i_won = Bitvy, které jsem vyhrál
ui-palette-send_all_replays = Odeslat všechny záznamy do ShipBuilds
ui-palette-send_all_replays_again = Odeslat všechny záznamy do ShipBuilds (ignorovat evidenci)
ui-palette-generate_stats_card = Vytvořit kartu statistik z vybraných záznamů
ui-palette-search_players = Hledat hráče...
ui-palette-my_matches_in_ship = Moje bitvy na lodi...
ui-palette-open_ship_in_armor_viewer = Otevřít loď v prohlížeči modelů...
ui-palette-open_ship_in_shiptool = Otevřít loď v ShipToolu...
ui-palette-players_title = Hledat hráče
ui-palette-my_ships_title = Moje bitvy na lodi
ui-palette-armor_ships_title = Otevřít loď v prohlížeči modelů
ui-palette-shiptool_ships_title = Otevřít loď v ShipToolu
ui-palette-players_placeholder = Hledat hráče podle jména...
ui-palette-my_ships_placeholder = Hledat lodě, které jste hráli...
ui-palette-armor_ships_placeholder = Hledat libovolnou loď podle názvu...
ui-palette-armor_ship_row = { $name } -- úroveň { $tier }, { $class }, { $nation }
ui-palette-back_hint = Esc: zpět
ui-palette-ships_loading = Načítání seznamu lodí...
ui-palette-ships_unavailable = Seznam lodí není k dispozici: { $reason }
ui-palette-matches_found = { $count ->
    [one] { $count } shoda
    [few] { $count } shody
   *[other] { $count } shod
}
ui-palette-sample_stats = Ladění: zobrazit ukázková data ve Statistikách
ui-palette-restore_stats = Ladění: zobrazit zaznamenaná data ve Statistikách

## ui.replay.hover
ui-replay-hover-ship = Loď
ui-replay-hover-map = Mapa
ui-replay-hover-mode = Režim
ui-replay-hover-blank_mode = Prázdný
ui-replay-hover-played = Odehráno
ui-replay-hover-stats = Statistiky
ui-replay-hover-damage = Poškození
ui-replay-hover-kills = Zabití
ui-replay-hover-result = Výsledek
ui-replay-hover-division = Divize
ui-replay-hover-twitch = Chat Twitch
ui-replay-hover-gross_credits = Získané kredity
ui-replay-hover-battle_cost = Cena bitvy
ui-replay-hover-net_credits = Čisté kredity

## ui.replay.renderer
ui-replay-renderer-export_video = Vykreslit do videa
ui-replay-renderer-export_clipboard = Vykreslit do schránky
ui-replay-renderer-export_saved = Video uloženo do { $path }
ui-replay-renderer-export_copied = Video zkopírováno do schránky
ui-replay-renderer-export_not_written = Video se nepodařilo vykreslit: { $reason }
ui-replay-renderer-pop_out = Otevřít v samostatném okně
ui-replay-renderer-export_path_unusable = Do tohoto umístění nelze zapisovat
ui-replay-renderer-batch_started = Vykreslování { $count ->
    [one] { $count } záznamu
    [few] { $count } záznamů
   *[other] { $count } záznamů
} do { $dir }
ui-replay-renderer-batch_finished = { $written ->
    [one] Vykreslen { $written } záznam
    [few] Vykresleny { $written } záznamy
   *[other] Vykresleno { $written } záznamů
}; { $failed } se nepodařilo vykreslit
ui-replay-renderer-batch_all_written = { $written ->
    [one] Vykreslen { $written } záznam
    [few] Vykresleny { $written } záznamy
   *[other] Vykresleno { $written } záznamů
}
ui-replay-renderer-batch_copied = { $written ->
    [one] Vykreslen { $written } záznam a vložen do schránky
    [few] Vykresleny { $written } záznamy a vloženy do schránky
   *[other] Vykresleno { $written } záznamů a vloženo do schránky
}
ui-replay-renderer-batch_clipboard_failed = Vykreslená videa se nepodařilo zkopírovat do schránky: { $reason }
ui-replay-renderer-draw_failed = Bitvu nelze vykreslit: { $reason }
ui-replay-renderer-batch_progress = Vykreslování { $done } z { $total }: { $replay }
ui-replay-renderer-batch_stopped = Vykreslování do { $dir } se zastavilo kvůli vnitřní chybě: { $reason }
ui-replay-renderer-baking = Čtení záznamu a procházení bitvy...
ui-replay-renderer-failed = Tento záznam nelze přehrát
ui-replay-renderer-play = Přehrát
ui-replay-renderer-pause = Pozastavit

## ui.renderer.annotations
ui-renderer-annotations-title = Kreslicí nástroje
ui-renderer-annotations-pin = Připnout kreslicí nástroje
ui-renderer-annotations-unpin = Odepnout kreslicí nástroje
ui-renderer-annotations-undo = Zpět
ui-renderer-annotations-redo = Znovu
ui-renderer-annotations-ship_hint = Najít loď
ui-renderer-annotations-no_ship = Není vybrána žádná loď
ui-renderer-annotations-nib = Šířka čáry
ui-renderer-annotations-thinner = Tenčí čára
ui-renderer-annotations-thicker = Silnější čára
ui-renderer-annotations-shortcuts_title = Klávesové zkratky
ui-renderer-annotations-shortcuts_tools = Nástroje
ui-renderer-annotations-shortcuts_actions = Akce
ui-renderer-annotations-tool_select = Výběr
ui-renderer-annotations-tool_arrow = Šipka
ui-renderer-annotations-tool_freehand = Volné kreslení
ui-renderer-annotations-tool_line = Čára
ui-renderer-annotations-tool_circle = Kruh
ui-renderer-annotations-tool_rectangle = Obdélník
ui-renderer-annotations-tool_triangle = Trojúhelník
ui-renderer-annotations-tool_measurement = Měření
ui-renderer-annotations-tool_text = Text
ui-renderer-annotations-tool_eraser = Guma
ui-renderer-annotations-action_undo = Zpět
ui-renderer-annotations-action_multi_select = Vícenásobný výběr
ui-renderer-annotations-action_stroke_width = Šířka čáry
ui-renderer-annotations-action_delete = Smazat
ui-renderer-annotations-action_cancel = Zrušit / zrušit výběr
ui-renderer-annotations-toggle_fill = Dalším kliknutím přepnete výplň
ui-renderer-annotations-clear_all = Vymazat vše
ui-renderer-annotations-edit = Upravit kresbu
ui-renderer-annotations-size = Velikost
ui-renderer-annotations-color = Barva
ui-renderer-annotations-custom_ink = Vlastní barva
ui-renderer-annotations-filled = Vyplněno
ui-renderer-annotations-locked = Anotace uzamkl hostitel
ui-renderer-annotations-text = Obsah
ui-renderer-annotations-text_hint = Napište text a stiskněte Enter
ui-renderer-annotations-text_size = Velikost textu
ui-renderer-annotations-smaller_text = Menší text
ui-renderer-annotations-larger_text = Větší text

## ui.armor.cast
ui-armor-cast-prompt = { $key }+kliknutím na trup přidáte bod zásahu
ui-armor-cast-empty = Zatím žádné body zásahu
ui-armor-cast-miss_nothing_under_pointer = Pod ukazatelem není žádný pancéřový plát
ui-armor-cast-miss_thickness_unknown = Pláty tohoto modelu nemají známou tloušťku, na kterou by šlo vystřelit
ui-armor-cast-miss_no_plate_on_path = Dráha střely z tohoto úhlu neprotíná žádný pancéřový plát

## ui.armor.pen
ui-armor-pen-search_hint = Hledat lodě k porovnání...
ui-armor-pen-add_a_ship = Vyhledejte a přidejte lodě výše pro porovnání průniku
ui-armor-pen-hover_a_plate = Najeďte na plát lodi pro jeho kontrolu
ui-armor-pen-awaiting_plate = najeďte na plát
ui-armor-pen-clear_all = Vymazat vše
ui-armor-pen-remove = Odebrat z porovnání
ui-armor-pen-firing_ship_tooltip = Použít střely této lodi pro simulaci trajektorie
ui-armor-pen-use_for_trajectory = Použít pro trajektorii
ui-armor-pen-no_shells = { $ship } nemá granáty hlavní baterie
ui-armor-pen-ifhe = IFHE
ui-armor-pen-ifhe_tooltip = Setrvačná roznětka HE granátů zvyšuje průnik HE o čtvrtinu
ui-armor-pen-ifhe_applied = IFHE použito: průbojnost HE +25%
ui-armor-pen-penetrates = prostřelí
ui-armor-pen-overmatches = přebíjí pancíř
ui-armor-pen-shatters = roztříští se
ui-armor-pen-angle_dependent = závisí na úhlu
ui-armor-pen-no_data = žádná data o průniku

## ui.armor.splash
ui-armor-splash-hint = Klikněte na pancíř v režimu rozstřiku a zjistěte, které zóny výbuch zasáhne
ui-armor-splash-half_extent = Poloviční rozměr výbuchu: { $value } jednotek modelu
ui-armor-splash-triangles = Trojúhelníky pancíře ve výbuchu: { $total }, prostřeleno: { $penetrated }
ui-armor-splash-no_zones = V tomto bodě se nepřekrývají žádné oblasti rozstřiku
ui-armor-splash-zones = Zóny ve výbuchu
ui-armor-splash-direct_hit = Přímý zásah
ui-armor-splash-hp = { $value } HP
ui-armor-splash-section = Zóny rozstřiku

## ui.armor.export
ui-armor-export-hull = Trup
ui-armor-export-contents = Obsah
ui-armor-export-contents_mesh = Model
ui-armor-export-contents_armor = Pancíř
ui-armor-export-contents_both = Model a pancíř
ui-armor-export-lod = Detail modelu
ui-armor-export-lod_tooltip = 0 je nejvyšší detail. Pancíř nemá úrovně detailu a není ovlivněn.
ui-armor-export-res = Rozlišení textur
ui-armor-export-res_full = Plné
ui-armor-export-res_2048 = 2048 px
ui-armor-export-res_1024 = 1024 px
ui-armor-export-res_512 = 512 px
ui-armor-export-camos = Kamufláže
ui-armor-export-camo_select_none = Nevybrat nic
ui-armor-export-camo_reset = Obnovit výchozí
ui-armor-export-loading_details = Načítání...
ui-armor-export-size_estimate = Odhadovaná velikost souboru: { $size }
ui-armor-export-size_breakdown = Geometrie { $geometry } (přesně), textury { $textures } (odhad)
ui-armor-export-size_incomplete = Nelze určit velikost { $count ->
    [one] { $count } kamufláže
    [few] { $count } kamufláží
   *[other] { $count } kamufláží
}; velikost může být neúplná
ui-armor-export-exporting = Exportování { $ship }...
ui-armor-export-already_running = Export již probíhá
ui-armor-export-exported = Exportováno: { $ship }
ui-armor-export-exported_with_size = Exportováno: { $ship } ({ $size })
ui-armor-export-vehicle_not_found = Plavidlo nebylo nalezeno
ui-armor-export-export_failed = Export selhal: { $error }

## ui.armor.outcome
ui-armor-outcome-penetration = Průstřel
ui-armor-outcome-citadel = Citadela
ui-armor-outcome-ricochet = Odražení
ui-armor-outcome-shatter = Roztříštění
ui-armor-outcome-overpenetration = Průstřel skrz
ui-armor-outcome-underwater = Pod vodou
ui-armor-outcome-unknown = Nerozpoznáno ({ $raw })
ui-armor-outcome-stopped = Zastavena v pancíři

## ui.armor.sim
ui-armor-sim-overmatch_rules_out_ricochet = Overmatch, takže bez odražení
ui-armor-sim-always_ricochet_band = Odražení, v pásmu jistého odražení
ui-armor-sim-ricochet_angle_too_low = Odražení není možné, úhel je příliš malý

## ui.tactics
ui-tactics-a_peers_board = Tabule sdílená jiným účastníkem této relace
ui-tactics-map = Mapa
ui-tactics-map_hint = Najít mapu
ui-tactics-mode = Režim
ui-tactics-pick_a_map = Vyberte mapu, na kterou chcete kreslit
ui-tactics-drawing = Vykreslování mapy...
ui-tactics-reset_view = Obnovit zobrazení
ui-tactics-add_cap = Přidat bod
ui-tactics-add_cap_tooltip = Umístit bod obsazení dalším kliknutím do mapy
ui-tactics-selected_cap = Bod { $letter }
ui-tactics-cap_radius = { $km } km
ui-tactics-cap_team = Tým
ui-tactics-cap_team_tooltip = Přepnout tým vybraného bodu obsazení
ui-tactics-cap_letter = Písmeno
ui-tactics-cap_letter_tooltip = Změnit písmeno vybraného bodu obsazení
ui-tactics-team_neutral = Neutrální
ui-tactics-team_one = Tým 1 (zelený)
ui-tactics-team_two = Tým 2 (červený)
ui-tactics-delete_cap = Smazat
ui-tactics-delete_cap_tooltip = Odstranit vybraný bod obsazení
ui-tactics-cap_replay_delete_tooltip = Bod obsazení načtený ze záznamu nelze smazat
ui-tactics-cap_narrow_tooltip = Zmenšit poloměr vybraného bodu obsazení
ui-tactics-cap_widen_tooltip = Zvětšit poloměr vybraného bodu obsazení
ui-tactics-undo_tooltip = Vrátit poslední změnu tabule ({ $shortcut })
ui-tactics-redo_tooltip = Znovu provést poslední vrácenou změnu tabule ({ $shortcut } nebo { $alternate })
ui-tactics-clear_caps = Vymazat přidané body
ui-tactics-clear_added_caps_tooltip = Odstranit body obsazení přidané uživatelem
ui-tactics-preset_name = Název tabule
ui-tactics-preset_save = Uložit
ui-tactics-preset_delete = Smazat
ui-tactics-reset_board = Obnovit tabuli
ui-tactics-reset_board_tooltip = Obnovit body podle vybraného režimu a vymazat kresby
ui-tactics-preset_needs_a_name = Nejprve tabuli pojmenujte
ui-tactics-preset_needs_a_map = Nejprve pro tabuli vyberte mapu
ui-tactics-preset_saved = Uloženo: { $name }
ui-tactics-preset_save_failed = Tabuli nelze uložit: { $error }
ui-tactics-preset_load_failed = Tabuli nelze otevřít: { $error }
ui-tactics-preset_delete_failed = Tabuli nelze odstranit: { $error }
ui-tactics-presets = Uložené tabule
ui-tactics-preset_open = Otevřít
ui-tactics-clear_drawing = Vymazat kresbu
ui-tactics-scan_replays = Načíst body ze záznamů
ui-tactics-scan_replays_tooltip = Přečíst záznamy a získat rozložení bodů obsazení pro režimy, ve kterých byly odehrány
ui-tactics-scan_needs_game_data = Nejprve načtěte build hry
ui-tactics-scan_failed = Čtení záznamů se zastavilo kvůli vnitřní chybě: { $error }
ui-tactics-scan_running = Čtení záznamů...
ui-tactics-scan_progress = Čtení záznamů... { $read } / { $total }
ui-tactics-scan_done = { $total ->
    [one] Přečten { $total } záznam
    [few] Přečteny { $total } záznamy
   *[other] Přečteno { $total } záznamů
} a { $added ->
    [one] nalezeno { $added } nové rozložení
    [few] nalezena { $added } nová rozložení
   *[other] nalezeno { $added } nových rozložení
}
ui-tactics-session_boards_full = Relace už má otevřen{ $limit ->
    [one] ou { $limit } tabuli
    [few] é { $limit } tabule
   *[other] o { $limit } tabulí
}, proto tato tabule zůstává na své mapě
ui-tactics-board_not_shared = Relace už má otevřen{ $limit ->
    [one] ou { $limit } tabuli
    [few] é { $limit } tabule
   *[other] o { $limit } tabulí
}, proto tato tabule nebude sdílena, dokud se některá nezavře
ui-tactics-action_straight_arrow = Rovná šipka
ui-tactics-action_turn_ship = Otočit umisťovanou loď
ui-tactics-action_ping = Označit místo na mapě
ui-tactics-peer_board_closed = Druhý účastník zavřel sdílenou taktickou tabuli
ui-tactics-placing = Umísťování: { $ship }
ui-tactics-side_friendly = Spojenecká
ui-tactics-side_enemy = Nepřátelská
ui-tactics-ink_white = Bílá barva
ui-tactics-ink_gray = Šedá barva
ui-tactics-ink_red = Červená barva
ui-tactics-ink_orange = Oranžová barva
ui-tactics-ink_yellow = Žlutá barva
ui-tactics-ink_green = Zelená barva
ui-tactics-ink_blue = Modrá barva
ui-tactics-ink_purple = Fialová barva
ui-tactics-ink_pink = Růžová barva
ui-tactics-no_map_art = Tento build neobsahuje grafiku pro tuto mapu
ui-tactics-ship_config = Konfigurace lodi
ui-tactics-hull = Trup
ui-tactics-hull_default = Výchozí
ui-tactics-modifiers = Modifikátory
ui-tactics-concealment_expert = Expert na maskování
ui-tactics-gun_range_mod = Mod. dostřelu hlavní baterie
ui-tactics-secondary_range_mod = Mod. dostřelu sekundární baterie
ui-tactics-ship_ranges = Kruhy dosahu
ui-tactics-shape = Tvar
ui-tactics-shape_size = Velikost
ui-tactics-shape_size_km = Velikost (km)
ui-tactics-shape_filled = Vyplněno
ui-tactics-shape_smaller = Zmenšit tvar
ui-tactics-shape_larger = Zvětšit tvar

## ui.launcher
ui-launcher-rescan = Znovu vyhledat
ui-launcher-add_install = Přidat instalaci...
ui-launcher-add_install_title = Instalační adresář World of Warships
ui-launcher-no_installs = Nebyly nalezeny žádné instalace. Přidejte instalaci, nebo nainstalujte hru níže.
ui-launcher-managed_by_steam = spravováno službou Steam
ui-launcher-checking_updates = kontrola aktualizací
ui-launcher-up_to_date = Aktuální
ui-launcher-update_available = Dostupná aktualizace: { $parts }
ui-launcher-not_installed = nenainstalováno: { $parts }
ui-launcher-check_failed = kontrola aktualizací selhala: { $error }
ui-launcher-recheck = Zkontrolovat znovu
ui-launcher-download = Stáhnout / aktualizovat...
ui-launcher-download_title = Kam nainstalovat build
ui-launcher-download_hint = Nová instalace má desítky GB; rozdílové aktualizace zatím nejsou podporovány, takže změněná část se stáhne celá znovu.
ui-launcher-pause = Pozastavit
ui-launcher-cancel = Zrušit
ui-launcher-resume = Pokračovat
ui-launcher-paused = Stahování pozastaveno; připravené soubory zůstávají zachovány.
ui-launcher-installed = Nainstalováno
ui-launcher-installed_skipped = Nainstalováno ({ $count ->
    [one] { $count } rozdílová část přeskočena
    [few] { $count } rozdílové části přeskočeny
   *[other] { $count } rozdílových částí přeskočeno
}: zatím nepodporováno, staženo, ale nepoužito)
ui-launcher-download_failed = Stahování selhalo: { $error }
ui-launcher-update_in_place = Aktualizace se instaluje do složky dané instalace. Pro aktualizaci zvolte { $path }.
ui-launcher-cancelled = Stahování zrušeno.
ui-launcher-launch_failed = Spuštění selhalo: { $error }
ui-launcher-use_for_toolkit = Použít pro toolkit
ui-launcher-install_heading = Nainstalovat hru
ui-launcher-install_hint = Nová instalace má desítky GB.
ui-launcher-install_title = Kam nainstalovat hru
ui-launcher-install = Nainstalovat...
ui-launcher-checking_version = kontrola dostupné verze
ui-launcher-version = verze { $version }
ui-launcher-version_unreported = verze klienta nebyla oznámena
ui-launcher-unavailable = nedostupné: { $error }
ui-launcher-retry = Zkusit znovu

## ui.launcher.account
ui-launcher-account-sign_in = Přihlásit se
ui-launcher-account-add_title = Přidat účet
ui-launcher-account-again_title = Přihlásit se znovu
ui-launcher-account-memory_only = Přihlášeno pouze pro tuto relaci. Přihlášení se neukládá, takže se po restartu budete muset přihlásit znovu.
ui-launcher-account-password_note = Vaše heslo se odesílá pouze společnosti Wargaming a nikdy se neukládá.
ui-launcher-account-realm_fixed = Region: { $realm }
ui-launcher-account-email = E-mail
ui-launcher-account-password = Heslo
ui-launcher-account-code = Dvoufázový kód
ui-launcher-account-code_required = Je vyžadován dvoufázový kód.
ui-launcher-account-use_backup_code = Použít záložní kód
ui-launcher-account-submit_code = Odeslat kód
ui-launcher-account-captcha = Toto přihlášení vyžaduje CAPTCHA, kterou tento spouštěč zatím neumí zobrazit. Přihlaste se jednou přes oficiální Wargaming Game Center nebo wargaming.net v prohlížeči a zkuste to znovu.

## ui.launcher.sign_in_error
ui-launcher-sign_in_error-wrong_credentials = Nesprávný e-mail nebo heslo.
ui-launcher-sign_in_error-two_factor_required = Tento účet vyžaduje dvoufázové schválení. Schvalte přihlášení ve Wargaming Auth nebo kódem z e-mailu a pak se přihlaste znovu.
ui-launcher-sign_in_error-two_factor_invalid = Dvoufázový kód je nesprávný nebo vypršel. Zadejte nový kód.
ui-launcher-sign_in_error-captcha_required = Wargaming vyžaduje CAPTCHA. Přihlaste se jednou v oficiálním Game Center nebo na wargaming.net a pak to zkuste znovu.
ui-launcher-sign_in_error-rate_limited = Příliš mnoho pokusů o přihlášení. Počkejte několik minut a pak to zkuste znovu.
ui-launcher-sign_in_error-account_banned = Tento účet je zablokován.
ui-launcher-sign_in_error-network_unreachable = Wargaming není dostupný. Zkontrolujte připojení k internetu.
ui-launcher-sign_in_error-service_unavailable = Přihlašovací služba Wargaming není dostupná. Zkuste to později.
ui-launcher-sign_in_error-session_expired = Uložené přihlášení vypršelo. Přihlaste se znovu.
ui-launcher-sign_in_error-keyring_locked = Systémová klíčenka je zamčená. Odemkněte ji a pak se přihlaste znovu.
ui-launcher-sign_in_error-not_saved = Přihlášeno, ale přihlášení se nepodařilo uložit. Po restartu se budete muset přihlásit znovu.
ui-launcher-sign_in_error-unexpected = Přihlášení se nezdařilo. Podrobnosti jsou v protokolu.

## ui.launcher.realm
ui-launcher-realm-eu = Evropa
ui-launcher-realm-na = Severní Amerika
ui-launcher-realm-asia = Asie

## ui.launcher.runner
ui-launcher-runner-looking = Hledání Protonu.
ui-launcher-runner-steam_proton = { $name } ze Steamu
ui-launcher-runner-umu = umu-run s { $name }
ui-launcher-runner-umu_default = umu-run s UMU-Proton
ui-launcher-runner-native = Hra běží nativně.
ui-launcher-runner-first_run_prefix = První spuštění vytvoří prefix Wine, což trvá několik sekund.
ui-launcher-runner-first_run_download = První spuštění stáhne UMU-Proton a běhové prostředí Steamu, asi 700 MB.
ui-launcher-runner-choose = Vyberte složku Protonu
ui-launcher-runner-automatic = Najít automaticky
ui-launcher-runner-detect = Hledat znovu
ui-launcher-runner-needed = Ke spuštění v Linuxu je potřeba Proton. Nainstalujte Steam s Protonem nebo umu-launcher.

## ui.replay.damage_share
ui-replay-damage_share-mode = Poškození jako podíl na celku druhé lodi
ui-replay-damage_share-dealt = { $pct } poškození, které způsobila { $ship }, šlo na { $other }.
ui-replay-damage_share-dealt_inverse = { $pct } poškození, které utrpěla { $other }, pocházelo od { $ship }.
ui-replay-damage_share-received = { $pct } poškození, které utrpěla { $ship }, pocházelo od { $other }.
ui-replay-damage_share-received_inverse = { $pct } poškození, které způsobila { $other }, šlo na { $ship }.
ui-replay-damage_share-hold = Podržte { $key } pro obrácení.
ui-replay-damage_share-release = Uvolněte { $key } pro návrat.

## ui.reindex
ui-reindex-context = { $count ->
    [one] Vynutit nové indexování
    [few] Vynutit nové indexování { $count } záznamů
   *[other] Vynutit nové indexování { $count } záznamů
}
ui-reindex-palette_by_version = Vynutit nové indexování záznamů: podle verze
ui-reindex-palette_all = Vynutit nové indexování záznamů: všechny
ui-reindex-versions_title = Vynutit nové indexování záznamů: podle verze
ui-reindex-versions_placeholder = Filtrovat verze hry...
ui-reindex-version_row = { $version } -- { $count ->
    [one] { $count } záznam
    [few] { $count } záznamy
   *[other] { $count } záznamů
}
ui-reindex-no_versions = Žádný uvedený záznam neobsahuje verzi hry
ui-reindex-confirm_title = Vynutit nové indexování záznamů
ui-reindex-confirm_ok = Znovu indexovat
ui-reindex-confirm_count = { $count ->
    [one] { $count } záznam bude znovu načten a jeho položka indexu přepsána.
    [few] { $count } záznamy budou znovu načteny a jejich položky indexu přepsány.
   *[other] { $count } záznamů bude znovu načteno a jejich položky indexu přepsány.
}
ui-reindex-confirm_range = Hráno od { $oldest } do { $newest }.
ui-reindex-confirm_undated = { $count ->
    [one] { $count } záznam k načtení nemá čitelné datum bitvy a nespadá do tohoto rozsahu.
    [few] { $count } záznamy k načtení nemají čitelné datum bitvy a nespadají do tohoto rozsahu.
   *[other] { $count } záznamů k načtení nemá čitelné datum bitvy a nespadá do tohoto rozsahu.
}
ui-reindex-confirm_downloads = Nejprve se stáhnou herní data pro tyto verze:
ui-reindex-confirm_unobtainable = Pro tyto verze nelze získat herní data, proto se { $count ->
    [one] jejich { $count } záznam přeskočí:
    [few] jejich { $count } záznamy přeskočí:
   *[other] jejich { $count } záznamů přeskočí:
}
ui-reindex-confirm_no_cache_dir = Není nastaven adresář mezipaměti herních dat, proto nelze stáhnout herní data pro tyto verze a { $count ->
    [one] jejich { $count } záznam se přeskočí:
    [few] jejich { $count } záznamy se přeskočí:
   *[other] jejich { $count } záznamů se přeskočí:
}
ui-reindex-confirm_no_build = { $count ->
    [one] { $count } záznam neuvádí build hry a bude přeskočen.
    [few] { $count } záznamy neuvádějí build hry a budou přeskočeny.
   *[other] { $count } záznamů neuvádí build hry a bude přeskočeno.
}
ui-reindex-confirm_no_version = { $count ->
    [one] { $count } záznam neuvádí čitelnou verzi hry a bude přeskočen.
    [few] { $count } záznamy neuvádějí čitelnou verzi hry a budou přeskočeny.
   *[other] { $count } záznamů neuvádí čitelnou verzi hry a bude přeskočeno.
}
ui-reindex-build_row = { $version } (build { $build }): { $count ->
    [one] { $count } záznam
    [few] { $count } záznamy
   *[other] { $count } záznamů
}
ui-reindex-nothing_listed = Seznam neobsahuje žádné záznamy k novému indexování.
ui-reindex-nothing_readable = Žádný z těchto záznamů nelze znovu indexovat: nejsou pro ně k dispozici herní data ({ $count } přeskočeno).
ui-reindex-no_game_data = Záznamy nelze číst, dokud není nastaven adresář hry.
ui-reindex-busy_index = Indexování již probíhá.
ui-reindex-busy_cache = Úloha herních dat již probíhá. Zkuste to znovu po jejím dokončení.
ui-reindex-planning = Zjišťování dostupných herních dat...
ui-reindex-no_index = Index záznamů není otevřen, nic nebylo znovu indexováno.
ui-reindex-done = { $indexed ->
    [one] Znovu indexován { $indexed } záznam
    [few] Znovu indexovány { $indexed } záznamy
   *[other] Znovu indexováno { $indexed } záznamů
}; { $skipped } přeskočeno, { $failed } nelze přečíst
ui-reindex-stopped = Nové indexování zastaveno: { $indexed } znovu indexováno, { $skipped } přeskočeno, { $failed } nelze přečíst
ui-reindex-stopped_before_reading = Nové indexování bylo zastaveno dříve, než byl přečten jakýkoli záznam.

## ui.index_folder
ui-index_folder-tooltip = Indexovat všechny záznamy v tomto seznamu, které index záznamů ještě neobsahuje
ui-index_folder-confirm_title = Indexovat záznamy
ui-index_folder-confirm_ok = Indexovat
ui-index_folder-confirm_count = { $count ->
    [one] { $count } záznam v tomto seznamu ještě není v indexu záznamů; bude načten a přidán do něj.
    [few] { $count } záznamy v tomto seznamu ještě nejsou v indexu záznamů; budou načteny a přidány do něj.
   *[other] { $count } záznamů v tomto seznamu ještě není v indexu záznamů; budou načteny a přidány do něj.
}
ui-index_folder-note_live = Indexované záznamy se přidají do indexu záznamů, ze kterého čte Hledání a Sledování hráčů.
ui-index_folder-note_folder = Indexované záznamy se přidají do indexu záznamů pod vlastním zdrojem tohoto adresáře ({ $dir }). Hledání a seznam hráčů ve Sledování hráčů je zahrnují. Seznam klanů ve Sledování hráčů čte pouze vlastní záznamy hry.
ui-index_folder-nothing_listed = Tento seznam neobsahuje žádné záznamy k indexování.
ui-index_folder-nothing_missing = Všechny záznamy v tomto seznamu jsou již indexovány.
ui-index_folder-unreadable_index = Index záznamů nelze načíst.
ui-index_folder-done = { $indexed ->
    [one] Indexován { $indexed } záznam
    [few] Indexovány { $indexed } záznamy
   *[other] Indexováno { $indexed } záznamů
}; přeskočeno { $skipped }, nelze načíst { $failed }
ui-index_folder-stopped = Indexování zastaveno: indexováno { $indexed }, přeskočeno { $skipped }, nelze načíst { $failed }
ui-index_folder-stopped_before_reading = Indexování bylo zastaveno dříve, než byl načten jakýkoli záznam.

## ui.replay_folders
ui-replay_folders-install = Hra
ui-replay_folders-watched = Sledováno: nové a změněné záznamy se zobrazí zde
ui-replay_folders-unwatched = Nesledováno: pro opětovné načtení použijte Obnovit
ui-replay_folders-unseen = { $count ->
    [one] { $count } nový nebo změněný záznam od vaší poslední návštěvy
    [few] { $count } nové nebo změněné záznamy od vaší poslední návštěvy
   *[other] { $count } nových nebo změněných záznamů od vaší poslední návštěvy
}
ui-replay_folders-missing = Tento adresář už neexistuje: { $dir }
ui-replay_folders-missing_hint = Otevře se zde při každém spuštění, dokud ho neodepnete.
ui-replay_folders-pin = Připnout
ui-replay_folders-unpin = Odepnout
ui-replay_folders-refresh = Obnovit
ui-replay_folders-close = Zavřít
ui-replay_folders-pins_unreadable = Připnuté adresáře záznamů nelze načíst.
ui-replay_folders-game_data_available = Pro uvedené záznamy jsou k dispozici herní data.
ui-replay_folders-browse = Procházet...
ui-replay_folders-recent_title = Otevřít adresář záznamů
ui-replay_folders-recent_placeholder = Filtrovat nedávné adresáře...
ui-replay_folders-recent_missing = Tento adresář už neexistuje a byl odebrán ze seznamu nedávných: { $dir }
ui-replay_folders-checking = Hledání { $dir }...
ui-replay_folders-indexing = Indexování { $dir }
ui-replay_folders-indexing_in_background = Tento adresář se stále indexuje
ui-replay_folders-search_while_indexing = Tento adresář se stále indexuje, takže výsledky ještě nejsou úplné. Po dokončení hledejte znovu.
ui-replay_folders-source_failed = Záznamy z tohoto adresáře nelze indexovat: { $error }
ui-replay_folders-restart_watch = Znovu spustit sledování
ui-replay_folders-watch_stopped = Sledování { $folder } se zastavilo: { $cause }.
ui-replay_folders-watch_restarting = Znovu se spustí za { $seconds } s (pokus { $attempt } z { $attempts }).
ui-replay_folders-watch_gave_up = Opětovné spuštění selhalo { $attempts ->
    [one] { $attempts }krát
    [few] { $attempts }krát
   *[other] { $attempts }krát
} a už se nezkouší.
ui-replay_folders-watch_restart_hint = Klikněte na červenou tečku nebo v nabídce karty zvolte Znovu spustit sledování, abyste ho spustili hned.
ui-replay_folders-watch_resumed = Sledování { $folder } pokračuje.
ui-replay_folders-watch_cause_backend = souborový systém nahlásil chybu: { $error }
ui-replay_folders-watch_cause_gone = složka byla přesunuta nebo odstraněna
ui-replay_folders-watch_cause_panicked = vnitřní chyba: { $error }
ui-replay_folders-watch_cause_exited = sledování neočekávaně skončilo
ui-replay_folders-dropped = Přetažené
ui-replay_folders-dropped_numbered = Přetažené { $number }
ui-replay_folders-dropped_count = { $count ->
    [one] { $count } přetažený záznam
    [few] { $count } přetažené záznamy
   *[other] { $count } přetažených záznamů
}
ui-replay_folders-dropped_no_source = Přetažené záznamy se indexují s vlastními adresáři. Pro hledání nebo indexování otevřete adresář.
ui-replay_folders-unreadable_replay = Nelze přečíst: { $error }

## ui.models
ui-models-heading = Modely
ui-models-loading = Načítání modelů...
ui-models-unavailable = Modely nejsou k dispozici
ui-models-search = Hledat lodě a modely...
ui-models-open = Otevřít
ui-models-export = Exportovat model
ui-models-copy_path = Kopírovat cestu k modelu
ui-models-path_copied = Zkopírováno: { $path }
ui-models-skin_replaces = Nahrazuje { $model }, když je nasazeno { $exterior }
ui-models-geometry_absent = Není v souborech hry
ui-models-geometry_none = Tento model nemá geometrii
ui-models-hardpoints_tooltip = Zobrazit upevňovací body
ui-models-common = Společné modely

## ui.models.group
ui-models-group-gameplay = Hra
ui-models-group-building = Budovy
ui-models-group-character = Postavy
ui-models-group-location = Lokace
ui-models-group-port = Přístavy
ui-models-group-style = Styly
ui-models-group-other = Další modely

## ui.models.building
ui-models-building-weapon = Zbraně budov
ui-models-building-unassigned = Nepřiřazené budovy
ui-models-building-unspecified = Budovy bez typu

## ui.models.misc
ui-models-misc-crane = Jeřáby
ui-models-misc-anchor = Kotvy
ui-models-misc-deck_fitting = Palubní kování
ui-models-misc-instrument = Přístroje
ui-models-misc-propeller = Lodní šrouby
ui-models-misc-searchlight = Světlomety
ui-models-misc-boat = Čluny
ui-models-misc-flag = Vlajky
ui-models-misc-insignia = Znaky
ui-models-misc-railing = Zábradlí
ui-models-misc-hatch = Průlezy
ui-models-misc-ventilation = Větrání
ui-models-misc-antenna = Antény
ui-models-misc-weapon = Zbraně
ui-models-misc-stowage = Úložné prostory
ui-models-misc-other = Ostatní

## ui.models.variant
ui-models-variant-dead = Vrak
ui-models-variant-skin = Vzhled

## ui.models.kind
ui-models-kind-ship = Lodě
ui-models-kind-gun = Děla
ui-models-kind-director = Řídicí stanoviště
ui-models-kind-finder = Dálkoměry
ui-models-kind-radar = Radary
ui-models-kind-catapult = Katapulty
ui-models-kind-aircraft = Letadla
ui-models-kind-projectile = Projektily
ui-models-kind-misc = Různé
ui-models-kind-cap = Body obsazení
ui-models-kind-other = Ostatní

## ui.models.sub_kind
ui-models-sub_kind-battleship = Bitevní lodě
ui-models-sub_kind-cruiser = Křižníky
ui-models-sub_kind-destroyer = Torpédoborce
ui-models-sub_kind-aircraft_carrier = Letadlové lodě
ui-models-sub_kind-submarine = Ponorky
ui-models-sub_kind-auxiliary = Pomocné lodě
ui-models-sub_kind-main_battery = Hlavní baterie
ui-models-sub_kind-secondary_battery = Sekundární baterie
ui-models-sub_kind-anti_aircraft = Protiletadlová děla
ui-models-sub_kind-torpedo_tubes = Torpédomety
ui-models-sub_kind-depth_charge_launcher = Vrhače hlubinných pum
ui-models-sub_kind-missile_launcher = Raketomety
ui-models-sub_kind-search_radar = Vyhledávací radary
ui-models-sub_kind-fire_control_radar = Radary řízení palby
ui-models-sub_kind-fighter = Stíhačky
ui-models-sub_kind-bomber = Bombardéry
ui-models-sub_kind-dive_bomber = Střemhlavé bombardéry
ui-models-sub_kind-scout = Průzkumná letadla
ui-models-sub_kind-torpedo = Torpéda
ui-models-sub_kind-bomb = Pumy
ui-models-sub_kind-rocket = Rakety
ui-models-sub_kind-depth_charge = Hlubinné pumy
ui-models-sub_kind-mine = Miny
ui-models-sub_kind-missile = Řízené střely
ui-models-sub_kind-jato = Startovací rakety
ui-models-sub_kind-shell = Granáty

## ui.models.part
ui-models-part-hull = Trup
ui-models-part-main_battery = Hlavní baterie
ui-models-part-secondaries = Sekundární výzbroj
ui-models-part-anti_aircraft = PVO
ui-models-part-torpedoes = Torpéda
ui-models-part-directors = Řídicí stanoviště
ui-models-part-finders = Dálkoměry
ui-models-part-radars = Radary
ui-models-part-depth_charges = Hlubinné pumy
ui-models-part-aircraft = Letadla
ui-models-part-other = Ostatní
ui-models-part-misc = Různé

## ui.model_view
ui-model_view-thickness_from_building = Tloušťka podle { $building }
ui-model_view-thickness_from = Tloušťka podle { $ship } ({ $hp })
ui-model_view-thickness_unknown = Tloušťka neznámá: tento model nenese žádná loď
ui-model_view-thickness_other_ships = Jiné lodě
ui-model_view-export_title = Exportovat model
ui-model_view-export_tooltip = Exportovat model do souboru GLB
ui-model_view-part_model = Model: { $model }
ui-model_view-part_hardpoint = Upevňovací bod: { $hardpoint }

## ui.model_view.part_group
ui-model_view-part_group-hull = Trup
ui-model_view-part_group-main_battery = Hlavní baterie
ui-model_view-part_group-secondary_battery = Sekundární výzbroj
ui-model_view-part_group-aa_guns = PVO
ui-model_view-part_group-torpedoes = Torpéda
ui-model_view-part_group-depth_charges = Hlubinné pumy
ui-model_view-part_group-fire_control = Řízení palby
ui-model_view-part_group-radar = Radary
ui-model_view-part_group-missiles = Raketomety
ui-model_view-part_group-decorations = Dekorace
ui-model_view-part_group-misc = Různé
ui-model_view-part_group-armor = Pancíř
ui-model_view-part_group-other = Ostatní

## ui.scene_problem
ui-scene_problem-cannot_show = { $name } nelze zobrazit
ui-scene_problem-geometry_absent = Geometrie tohoto modelu není ve vašich herních souborech.
ui-scene_problem-model_unreadable = Data tohoto modelu nelze načíst. Podrobnosti jsou v protokolu.
ui-scene_problem-ship_unreadable = Data této lodi nelze načíst. Podrobnosti jsou v protokolu.
ui-scene_problem-no_meshes = Tento model nemá žádné sítě.
ui-scene_problem-no_meshes_at_lod = Tento model nemá na zvolené úrovni detailů žádné sítě.
ui-scene_problem-no_visible_surface = Tento model nemá žádný viditelný povrch k vykreslení.
ui-scene_problem-section_stand_in = Tato část trupu nemá vlastní geometrii. Loď tuto část trupu vykresluje v jiné sekci.

## ui.armor.option_tabs
ui-armor-option_tabs-label = Karty možností
ui-armor-option_tabs-ship = Loď
ui-armor-option_tabs-layers = Vrstvy
ui-armor-option_tabs-analysis = Analýza
ui-armor-option_tabs-configuration = Konfigurace
ui-armor-option_tabs-hull_parts = Části trupu
ui-armor-option_tabs-tab_matches = { $tab }, shod: { $count }
ui-armor-option_tabs-empty = Nic na této kartě se na zobrazený model nevztahuje.
ui-armor-option_tabs-no_choices = Tento model nemá trup, modul, kamufláž ani úroveň detailu na výběr.

## ui.armor.hidden_ship
ui-armor-hidden_ship-clan_rental = Klanová zápůjčka
ui-armor-hidden_ship-other_class = Není třída lodi

## ui.armor.textures
ui-armor-textures-title = Textury
ui-armor-textures-hint = Hra místo zabaleného souboru načte soubor se stejnou cestou ve složce res_mods daného buildu. Kliknutím pravým tlačítkem na texturu tuto cestu zkopírujete.
ui-armor-textures-under_pointer = Pod kurzorem: { $material }
ui-armor-textures-reading = Načítání textur...
ui-armor-textures-summary = { $materials ->
    [one] { $materials } materiál
    [few] { $materials } materiály
   *[other] { $materials } materiálů
}, { $textures ->
    [one] { $textures } textura
    [few] { $textures } textury
   *[other] { $textures } textur
}
ui-armor-textures-no_material = Žádný materiál
ui-armor-textures-unresolved = Cesta není v assets.bin
ui-armor-textures-absent = Není v nainstalovaných balíčcích
ui-armor-textures-unreadable = Hlavičku DDS nelze přečíst
ui-armor-textures-unknown_format = Nerozpoznaný formát
ui-armor-textures-details = { $format }, { $size }, { $count ->
    [one] { $count } soubor
    [few] { $count } soubory
   *[other] { $count } souborů
}, { $bytes }
ui-armor-textures-role_albedo = Albedo
ui-armor-textures-role_normal = Normála
ui-armor-textures-role_metal_gloss = Kov-lesk
ui-armor-textures-role_ambient_occlusion = Ambientní okluze
ui-armor-textures-role_detail = Detail
ui-armor-textures-role_name_matched = Albedo, nalezeno podle názvu souboru
ui-armor-textures-copy_path = Kopírovat cestu
ui-armor-textures-copy_overrides = { $count ->
    [one] Kopírovat cestu res_mods
    [few] Kopírovat { $count } cesty res_mods
   *[other] Kopírovat { $count } cest res_mods
}
ui-armor-textures-paths_copied = { $count ->
    [one] Zkopírována { $count } cesta
    [few] Zkopírovány { $count } cesty
   *[other] Zkopírováno { $count } cest
}
ui-armor-textures-no_build = Herní data nejsou načtena, takže složka modů buildu není známa.
ui-armor-textures-show_in_unpacker = Zobrazit v rozbalovači zdrojů
ui-armor-textures-show_textures = Zobrazit textury
ui-armor-textures-extract = Extrahovat soubory...
ui-armor-textures-extract_title = Extrahovat soubory textur do
ui-armor-textures-extracting = Extrahování souborů textur...
ui-armor-textures-extracted = { $count ->
    [one] Extrahován { $count } soubor
    [few] Extrahovány { $count } soubory
   *[other] Extrahováno { $count } souborů
} do { $folder }
ui-armor-textures-extract_failed = Soubory textur nelze extrahovat: { $reason }
ui-armor-textures-replace_title = Nahradit existující soubory?
ui-armor-textures-replace_description = { $count ->
    [one] { $count } z těchto souborů již je v { $folder }. Extrahování jej nahradí.
    [few] { $count } z těchto souborů již jsou v { $folder }. Extrahování je nahradí.
   *[other] { $count } z těchto souborů již je v { $folder }. Extrahování je nahradí.
}
ui-armor-textures-replace = Nahradit

## ui.settings.mcp
ui-settings-mcp-enabled = Zapnout server MCP
ui-settings-mcp-enabled_description = Poskytuje záznamy a herní data asistentům AI přes MCP. Zobrazí ovladač ve stavovém řádku.
ui-settings-mcp-start_on_launch = Spouštět s programem
ui-settings-mcp-start_on_launch_description = Spustí server při otevření WoWs Toolkit.
ui-settings-mcp-bind_address = Adresa naslouchání
ui-settings-mcp-bind_address_description = Adresa smyčky (loopback), na které server naslouchá, například 127.0.0.1 nebo ::1. Server je dostupný jen z tohoto počítače.
ui-settings-mcp-port = Port
ui-settings-mcp-port_description = TCP port naslouchání. Při prvním zapnutí zvolen náhodně a zachován.
ui-settings-mcp-port_unset = Zvolí se při prvním zapnutí
ui-settings-mcp-address_not_loopback = { $input } není adresa smyčky (loopback). Server naslouchá jen na tomto počítači, například na 127.0.0.1.
ui-settings-mcp-address_invalid = { $input } není IP adresa
ui-settings-mcp-port_invalid = { $input } není port od 1 do 65535
ui-settings-mcp-port_in_use = Tento port používá jiný program. Zvolte jiný port.

## ui.mcp
ui-mcp-started = Server MCP běží na { $url }
ui-mcp-copy_url = Kopírovat URL
ui-mcp-start_failed = Server MCP nelze spustit: { $reason }
ui-mcp-port_in_use = port { $port } na { $address } používá jiný program
ui-mcp-no_watchdog = dozor nad úlohami na pozadí neběží
ui-mcp-status_running = Server MCP běží na { $url }. Kliknutím zastavíte.
ui-mcp-status_starting = Server MCP se spouští na { $address }
ui-mcp-status_failed = Server MCP se nepodařilo spustit. Kliknutím zkusíte znovu.
ui-mcp-status_stopped = Server MCP je zastaven. Kliknutím spustíte.

## ui.settings.local_api
ui-settings-local_api-enabled = Zapnout místní API
ui-settings-local_api-enabled_description = Poskytuje aktuální zápas, podrobnosti o lodích, herní překlady a indexované záznamy programům na tomto počítači přes HTTP a WebSocket. Když je zapnuto, spouští se spolu s programem.
ui-settings-local_api-port = Port
ui-settings-local_api-port_description = Port TCP, na kterém se naslouchá. API je dostupné pouze z tohoto počítače.
ui-settings-local_api-docs = Dokumentace API
ui-settings-local_api-docs_description = Koncové body, formáty zpráv a příklady.

## ui.local_api
ui-local_api-started = Místní API běží na { $url }
ui-local_api-start_failed = Místní API nelze spustit: { $reason }

## ui.launcher.opt_in
ui-launcher-opt_in-setting = Povolit spouštěč hry
ui-launcher-opt_in-description = Hrajte World of Warships z toolkitu na Linuxu, přihlášeni svým účtem Wargaming.
ui-launcher-opt_in-title = Povolit spouštěč hry?
ui-launcher-opt_in-notice_account = Používáním funkce spouštěče berete na vědomí, že tato funkce není scénářem podporovaným vývojářem hry. Zadáváte své heslo přímo do této aplikace, která, pokud jí nedůvěřujete, by mohla být použita k odcizení vašeho účtu (ačkoli vývojář aplikace nic takového dělat nechce).
ui-launcher-opt_in-notice_reports = Dále berete na vědomí, že pokud tuto funkci používáte, nebudete vývojáři hry hlásit grafické chyby ani chyby spolehlivosti, pokud skutečně nevěříte, že jde o multiplatformní problém, který NEPOSTIHUJE POUZE Linux.
ui-launcher-opt_in-continue = Pokračovat
ui-launcher-opt_in-cancel = Zrušit

## ui.launcher.keyring
ui-launcher-keyring-unencrypted = Vaše přihlášení se ukládá nešifrovaně do datové složky aplikace, protože není k dispozici žádný poskytovatel Secret Service (například GNOME Keyring, KeePassXC nebo KDE Wallet).
ui-launcher-keyring-how = Jak ho ponechat šifrované
ui-launcher-keyring-how_detail = Nainstalujte a spusťte poskytovatele Secret Service, například GNOME Keyring, KeePassXC nebo KDE Wallet, a pak toolkit restartujte. Uložená přihlášení se do něj přesunou.
ui-launcher-keyring-unlock_hint = Systémová klíčenka může požádat o odemčení, aby toolkit mohl načíst vaše uložené přihlášení.

## ui.launcher.play
ui-launcher-play-play = Hrát
ui-launcher-play-play_through_steam = Hrát přes Steam
ui-launcher-play-set_up_game = Nastavit hru
ui-launcher-play-set_up_runner = Nastavit Proton
ui-launcher-play-sign_in_again = Přihlásit se znovu
ui-launcher-play-update = Aktualizovat { $size }
ui-launcher-play-updating = Aktualizace { $percent }%
ui-launcher-play-updating_unknown = Aktualizace
ui-launcher-play-paused = Pozastaveno
ui-launcher-play-starting = Spouštění...
ui-launcher-play-running = Spuštěno
ui-launcher-play-in_battle = V bitvě
ui-launcher-play-menu = Účty a možnosti hry

## ui.launcher.popover
ui-launcher-popover-game = World of Warships
ui-launcher-popover-no_install = Není nastavena žádná instalace hry.
ui-launcher-popover-update_available = Dostupná aktualizace
ui-launcher-popover-check_failed = Nepodařilo se zkontrolovat aktualizace
ui-launcher-popover-accounts = Účty
ui-launcher-popover-no_accounts = Zatím žádné účty. Přidejte účet, abyste mohli hrát přihlášeni.
ui-launcher-popover-close_to_switch = Pro přepnutí účtu zavřete hru.
ui-launcher-popover-default = Výchozí
ui-launcher-popover-ready = Připraveno
ui-launcher-popover-restoring = Kontrola...
ui-launcher-popover-not_saved = Neuloženo
ui-launcher-popover-unencrypted = Uloženo nešifrovaně
ui-launcher-popover-keyring_locked = Klíčenka je zamčená: odemkněte ji pro obnovení uložených přihlášení
ui-launcher-popover-forget = Odebrat
ui-launcher-popover-sign_out = Odhlásit se
ui-launcher-popover-expires_in = Vyprší za { $duration }
ui-launcher-popover-expired = Relace vypršela
ui-launcher-popover-expiry_unknown = Platnost neznámá
ui-launcher-popover-make_default = Nastavit jako výchozí
ui-launcher-popover-account_actions = Akce účtu
ui-launcher-popover-play_anyway = Přesto hrát
ui-launcher-popover-play_safe_mode = Hrát v nouzovém režimu
ui-launcher-popover-add_account = Přidat účet...
ui-launcher-popover-game_settings = Nastavení hry...
ui-launcher-popover-installs = Instalace a nastavení...
ui-launcher-popover-open_replay = Otevřít záznam ve hře...

## ui.launcher.palette
ui-launcher-palette-play = Hrát
ui-launcher-palette-play_as = Hrát jako { $nickname } ({ $realm })
ui-launcher-palette-game_settings = Nastavení hry
ui-launcher-palette-add_account = Přidat účet
ui-launcher-palette-update = Aktualizovat World of Warships
ui-launcher-palette-open_replay = Otevřít záznam ve hře

## ui.launcher.installs
ui-launcher-installs-toolkit = Herní adresář toolkitu
ui-launcher-installs-played = Výchozí účet hraje tuto instalaci
ui-launcher-installs-play_from = Hrát odsud
ui-launcher-installs-update = Aktualizovat

## ui.launcher.wgc_login
ui-launcher-wgc_login-label = Použít přihlášení Wargaming
ui-launcher-wgc_login-about = Spouští tuto instalaci ze Steamu přes přihlášení toolkitu místo přes Steam. Nastavení a záznamy se uchovávají odděleně od spuštění přes Steam. Peněženka Steamu, úspěchy a odehraný čas v tomto režimu nefungují.
ui-launcher-wgc_login-steam_accounts = Účty vytvořené přes Steam potřebují e-mail a heslo. Nejprve je přidejte ve správě účtu Wargaming.
ui-launcher-wgc_login-steam_accounts_link = Jak přidat e-mail a heslo
ui-launcher-wgc_login-ready = Soubory Game Center připraveny
ui-launcher-wgc_login-fetchable = Zapnutím se stáhnou soubory Game Center od WG pro tento build ({ $size }).
ui-launcher-wgc_login-downloading = Stahování souborů Game Center: { $percent }%
ui-launcher-wgc_login-downloading_unknown = Stahování souborů Game Center
ui-launcher-wgc_login-checking = Hledání souborů Game Center pro tento build...
ui-launcher-wgc_login-needs_sign_in = Nejprve přidejte do toolkitu účet Wargaming.
ui-launcher-wgc_login-unavailable = Pro tento build není k dispozici: { $error }

## ui.launcher.replay
ui-launcher-replay-no_install = Žádná instalace nemá build hry { $build }. Pro přehrání tohoto záznamu si ponechte nebo nainstalujte kopii tohoto buildu.

## ui.launcher.setup
ui-launcher-setup-title = Nastavení World of Warships
ui-launcher-setup-game = Hra
ui-launcher-setup-proton = Proton
ui-launcher-setup-accounts = Účty
ui-launcher-setup-replays = Záznamy
ui-launcher-setup-game_question = Kterou kopii hry má toolkit používat?
ui-launcher-setup-none_found = Na tomto počítači nebyla nalezena žádná instalace.
ui-launcher-setup-choose_folder = Vybrat složku...
ui-launcher-setup-install_new = Nainstalovat novou kopii...
ui-launcher-setup-proton_explain = V Linuxu hra běží přes Proton: ze Steamu, pokud je Steam nainstalován, jinak přes umu-run.
ui-launcher-setup-proton_ready = Proton nalezen.
ui-launcher-setup-accounts_explain = Přihlaste se k účtům Wargaming, za které hrajete. Tlačítko Hrát přihlásí hru výchozím účtem.
ui-launcher-setup-replays_explain = Jakmile hra uchovává tento počet záznamů, maže ty nejstarší.
ui-launcher-setup-skip = Přeskočit nastavení
ui-launcher-setup-back = Zpět
ui-launcher-setup-next = Další
ui-launcher-setup-done = Hotovo

## ui.launcher.game_settings
ui-launcher-game_settings-title = Nastavení hry
ui-launcher-game_settings-build = build { $build }
ui-launcher-game_settings-display = Zobrazení
ui-launcher-game_settings-graphics = Grafika
ui-launcher-game_settings-sound = Zvuk
ui-launcher-game_settings-replays = Záznamy
ui-launcher-game_settings-locked = Hra je spuštěna. Při ukončení tyto soubory přepíše, proto jsou do té doby jen pro čtení.
ui-launcher-game_settings-footer = Zapisuje se do souborů předvoleb hry. Uchovává se záloha.
ui-launcher-game_settings-cancel = Zrušit
ui-launcher-game_settings-save = Uložit
ui-launcher-game_settings-saved = Nastavení hry uloženo.
ui-launcher-game_settings-no_install = Není nastavena žádná instalace hry.
ui-launcher-game_settings-window_mode = Režim okna
ui-launcher-game_settings-windowed = V okně
ui-launcher-game_settings-borderless = Bez okrajů
ui-launcher-game_settings-fullscreen = Celá obrazovka
ui-launcher-game_settings-monitor = Monitor
ui-launcher-game_settings-monitor_name = Název monitoru
ui-launcher-game_settings-resolution = Rozlišení celé obrazovky
ui-launcher-game_settings-width = Šířka
ui-launcher-game_settings-height = Výška
ui-launcher-game_settings-refresh = Obnovovací frekvence
ui-launcher-game_settings-display_rate = Frekvence zobrazení
ui-launcher-game_settings-vsync = Vertikální synchronizace
ui-launcher-game_settings-ui_scale = Měřítko rozhraní
ui-launcher-game_settings-battle_fps = Omezení snímkové frekvence v bitvě
ui-launcher-game_settings-port_fps = Omezení snímkové frekvence v přístavu
ui-launcher-game_settings-unlimited = Neomezeno
ui-launcher-game_settings-skip_intro = Přeskočit úvodní video
ui-launcher-game_settings-master = Hlavní hlasitost
ui-launcher-game_settings-music_port = Hudba v přístavu
ui-launcher-game_settings-music_battle = Hudba v bitvě
ui-launcher-game_settings-preset = Předvolba
ui-launcher-game_settings-antialiasing = Vyhlazování hran
ui-launcher-game_settings-textures = Kvalita textur
ui-launcher-game_settings-filtering = Filtrování textur
ui-launcher-game_settings-shadows = Kvalita stínů
ui-launcher-game_settings-graphics_note = Grafiku měňte ve hře. Ta ji ověří vůči vašemu hardwaru.
ui-launcher-game_settings-replays_kept = Počet uchovávaných záznamů
ui-launcher-game_settings-replays_kept_zero = Uchovávejte alespoň jeden záznam.
ui-launcher-game_settings-versioned = Řadit záznamy podle verze hry
ui-launcher-game_settings-replays_note = Zapisuje se do res_mods tohoto buildu. Nouzový režim jej nepoužívá.
ui-launcher-game_settings-absent = Není nastaveno v souborech hry
ui-launcher-game_settings-unrecognized = Neznámá hodnota: { $value }
ui-launcher-game_settings-not_a_number = { $field }: zadejte číslo.

## ui.settings.launcher
ui-settings-launcher-installs = Instalace hry
ui-settings-launcher-installs_description = Instalace hry, které spouštěč spouští a aktualizuje.
ui-settings-launcher-runner = Proton (Linux)
ui-settings-launcher-runner_description = Jak hra běží v Linuxu. Proton Experimental nebo nejnovější Proton ze Steamu se najde automaticky, jinak se použije umu-run.
ui-settings-launcher-launch_args = Argumenty spuštění
ui-settings-launcher-launch_args_description = Další argumenty příkazového řádku pro hru, jeden na řádek.
ui-settings-launcher-environment = Prostředí
ui-settings-launcher-environment_description = Proměnné prostředí pro hru, KEY=VALUE, jedna na řádek.
ui-settings-launcher-safe_mode_args = Argumenty nouzového režimu
ui-settings-launcher-safe_mode_args_description = Argumenty přidané při spuštění hry v nouzovém režimu, jeden na řádek.
