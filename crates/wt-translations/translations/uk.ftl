# You are encouraged to suggest edits to this file on GitHub by either filing
# an issue, editing the file directly and creating a pull request, or just
# mentioning it in the Discord.
## meta
meta-language_name = Українська

## dialog
dialog-continue_in_english = Продовжити англійською
dialog-continue_in_language = Продовжити українською
dialog-select_language = Обрати мову
dialog-machine_translation_warning = Більшість перекладів було згенеровано машинним перекладом і можуть бути неточними.

## ui.tabs
ui-tabs-unpacker = Розпакувальник ресурсів
ui-tabs-settings = Налаштування
ui-tabs-replay_parser = Інспектор реплеїв
ui-tabs-player_tracker = Відстеження гравців
ui-tabs-armor_viewer = Перегляд броні
ui-tabs-model_viewer = Перегляд моделей
ui-tabs-stats = Статистика
ui-tabs-directory_stats = Статистика { $dir }
ui-tabs-close_directory_stats = Закрити статистику каталогу
ui-tabs-search_stats = Статистика: { $query }
ui-tabs-close_search_stats = Закрити статистику пошуку
ui-tabs-search = Пошук
ui-tabs-search_these_replays_unavailable = Ці реплеї ще не проіндексовано
ui-tabs-zoom_in_panel = Збільшити
ui-tabs-zoom_out_panel = Зменшити
ui-tabs-close_panel = Закрити
ui-tabs-close_tab = Закрити
ui-tabs-close_other_tabs = Закрити інші
ui-tabs-close_tabs_to_the_right = Закрити праворуч

## ui.buttons
ui-buttons-yes = Так
ui-buttons-no = Ні
ui-buttons-send_replays = Надсилати реплеї
ui-buttons-send_build_data = Надсилати лише дані збірок
ui-buttons-send_nothing = Нічого не надсилати
ui-buttons-switch_to_replays = Перейти на реплеї
ui-buttons-keep_current = Залишити поточне
ui-buttons-stop = Зупинити
ui-buttons-copy = Копіювати
ui-buttons-cancel = Скасувати
ui-buttons-continue_ = Продовжити
ui-buttons-install_update = Встановити оновлення
ui-buttons-view_release = Переглянути реліз
ui-buttons-clear_settings = Скинути налаштування
ui-buttons-more_options = Більше параметрів
ui-buttons-create_issue = Створити завдання
ui-buttons-discord = Discord
ui-buttons-github = GitHub
ui-buttons-view_github = Переглянути проєкт на GitHub
ui-buttons-choose = Обрати...
ui-buttons-reset = Скинути
ui-buttons-clear = Очистити
ui-buttons-select_all = Вибрати все
ui-buttons-download = Завантажити
ui-buttons-retry = Повторити

## ui.menu
ui-menu-file = Файл
ui-menu-check_updates = Перевірити оновлення
ui-menu-about = Про програму
ui-menu-quit = Вийти

## ui.windows
ui-windows-build_consent = Згода на збір даних про збірки
ui-windows-replay_migration = Перехід на надсилання реплеїв
ui-windows-crash_detected = Виявлено збій програми
ui-windows-update_available = Доступне оновлення
ui-windows-network_warning = Попередження про мережу
ui-windows-download_game_data = Завантаження даних гри
ui-windows-error = Помилка
ui-windows-software_encode = Немає GPU-кодувальника відео
ui-windows-about = Про програму
ui-windows-tactics_board = Тактична дошка
ui-windows-minimize = Згорнути
ui-windows-maximize = Розгорнути
ui-windows-restore = Відновити
ui-windows-close = Закрити

## ui.dialogs
ui-dialogs-build_consent_message = Чи бажаєте ви надсилати інформацію про збірки гравців з рангових та випадкових боїв розробнику? Цей збір даних допомагає спільноті масово аналізувати збірки гравців. Ви можете відмовитися будь-коли в налаштуваннях.
ui-dialogs-replay_migration_message = Toolkit тепер може надсилати повні реплеї, що дає значно детальніший аналіз добору команд, ніж самі лише дані збірок. Бої, у яких ви граєте на тестовому кораблі, не надсилаються. Бажаєте перейти на надсилання повних реплеїв?
ui-dialogs-crash_message = Схоже, що WoWs Toolkit аварійно завершив роботу під час останнього запуску. Якщо ви бажаєте повідомити про цю проблему, будь ласка, створіть завдання на GitHub або приєднайтесь до серверу Discord і надайте наведену нижче інформацію.
ui-dialogs-crash_clear_settings = Якщо з якоїсь причини збережені дані програми можуть бути причиною, ви можете спробувати скинути налаштування, натиснувши кнопку нижче. Це очистить усі налаштування. Відстежувані гравці збережуться. Ваші реплеї та дані WoWs залишаться в безпеці.
ui-dialogs-update_message = Доступна версія { $tag } WoWs Toolkit
ui-dialogs-update_notes = Примітки до випуску
ui-dialogs-update_asset_pending = Завантаження для Windows ще недоступне. Перегляньте реліз, щоб дізнатися стан збірки.
ui-dialogs-update_windows_only = Доступне оновлення, але наразі підтримується лише Windows.
ui-dialogs-p2p_warning = Спільні сесії використовують однорангову мережу. Інші користувачі в сесії можуть бачити вашу IP-адресу.
ui-dialogs-software_encode_message = Підтримуваний GPU-кодувальник відео не знайдено, тому експорт кодуватиметься програмно. Це значно повільніше, і довгий бій може зайняти кілька хвилин.
ui-dialogs-download_game_data_intro = Деяким реплеям потрібні дані гри, які не встановлено. Оберіть збірки для завантаження.
ui-dialogs-download_build_row = Версія { $version } (збірка { $build })
ui-dialogs-download_replays_needing = потрібно для { $count ->
    [one] { $count } реплею
    [few] { $count } реплеїв
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
}
ui-dialogs-download_availability_exact = опубліковано
ui-dialogs-download_availability_nearest = точного збігу немає, найближча - { $version } (збірка { $build })
ui-dialogs-download_availability_unpublished = ніколи не публікувалося
ui-dialogs-download_availability_unreachable = опубліковано, але не вдалося прочитати список файлів
ui-dialogs-download_plan_pending = Визначення, що потрібно завантажити...
ui-dialogs-download_objects_to_fetch = Об'єктів до завантаження для позначених збірок: { $count }
ui-dialogs-download_plan_failed = Не вдалося визначити, що потрібно завантажити
ui-dialogs-download_plan_no_cache_dir = Каталог кешу даних гри не задано. Оберіть його в налаштуваннях і спробуйте знову.
ui-dialogs-file_dialog_failed = Не вдалося відкрити діалог вибору файлу: { $reason }

## ui.labels
ui-labels-error_occurred = Сталася помилка:
ui-labels-made_by = Автор: landaire.
ui-labels-credits = Подяка Trackpad, TTaro, lkolbly за їхній внесок.
ui-labels-pr_credits = Дані та формула розрахунку персонального рейтингу (PR) надані WoWs Numbers.
ui-labels-suppress_warning = Більше не показувати
ui-labels-more_info = Детальніше
ui-labels-app_version = Версія { $version }
ui-labels-project_license = WoWs Toolkit поширюється за ліцензією { $license }.
ui-labels-third_party_notices = Повідомлення сторонніх компонентів
ui-labels-notices_search_hint = Пошук у повідомленнях
ui-labels-no_matching_notices = Немає повідомлень, що відповідають запиту.

## ui.messages
ui-messages-bug_report_info_copied = Інформацію для звіту про помилку скопійовано.
ui-messages-update_downloading = Завантаження оновлення: { $read } з { $total }
ui-messages-update_downloading_unknown = Завантаження оновлення: { $read } наразі
ui-messages-app_up_to_date = Програма оновлена
ui-messages-checking_app_updates = Перевірка оновлень застосунку...
ui-messages-update_starting = Завантаження оновлення...
ui-messages-update_check_failed = Не вдалося перевірити оновлення програми
ui-messages-game_data_loaded = Дані гри успішно завантажено
ui-messages-no_replays_detected = Реплеї не виявлено. Чи правильно вказано каталог WoWs?
ui-messages-game_data_builds_downloaded = Завантажено ігрові дані для { $count ->
    [one] { $count } версії
    [few] { $count } версій
    [many] { $count } версій
   *[other] { $count } версій
}
ui-messages-game_data_download_failed = Не вдалося завантажити дані гри
ui-messages-game_data_up_to_date = Дані гри актуальні
ui-messages-game_data_updates_available = { $count ->
    [one] Для { $count } кешованої збірки доступні новіші дані
    [few] Для { $count } кешованих збірок доступні новіші дані
    [many] Для { $count } кешованих збірок доступні новіші дані
   *[other] Для { $count } кешованих збірок доступні новіші дані
}
ui-messages-game_data_cache_valid = Кеш даних гри дійсний і відповідає віддаленому репозиторію
ui-messages-game_data_cache_invalid = { $count ->
    [one] { $count } кешована збірка застаріла або пошкоджена
    [few] { $count } кешовані збірки застарілі або пошкоджені
    [many] { $count } кешованих збірок застарілі або пошкоджені
   *[other] { $count } кешованих збірок застарілі або пошкоджені
}
ui-messages-replay_load_failed = Не вдалося завантажити реплей
ui-messages-twitch_token_invalid = Токен Twitch недійсний або закінчився. Будь ласка, оновіть його в налаштуваннях.
ui-messages-wows_dir_invalid = Каталог World of Warships недійсний. Перевірте шлях у налаштуваннях.
ui-messages-graphics_fallback = Під час одного з попередніх запусків вікно не було намальовано, тому замість відеокарти його малює процесор. Це може бути повільніше.
ui-messages-graphics_fallback_retry = Використати відеокарту наступного разу
ui-messages-replay_spam_protection = Від'єднано: хост занадто швидко відкриває реплеї
ui-messages-wows_dir_not_set = Каталог World of Warships не задано
ui-messages-constants_version_mismatch =
    Версія файлу карти даних реплеїв не відповідає версії гри.
    Результати після бою можуть бути неточними. Будь ласка, зачекайте, поки розробники оновлять карту на сервері.
ui-messages-session_started = Сесію розпочато
ui-messages-user_joined = { $name } приєднався
ui-messages-user_timeout = { $name } — тайм-аут
ui-messages-user_left = { $name } покинув сесію
ui-messages-session_ended = Сесію завершено
ui-messages-session_error = Помилка сесії: { $msg }
ui-messages-connected_to_session = Підключено до сесії
ui-messages-host_opened_replay = Хост відкрив реплей: { $name }
ui-messages-host_closed_replay = Хост закрив реплей
ui-messages-session_rejected = Сесію відхилено: { $reason }
ui-messages-drop_not_a_replay = Це не файл реплею
ui-messages-drop_not_replays = Це не файли реплеїв
ui-messages-drop_skipped = Пропущено { $count ->
    [one] { $count } перетягнутий файл, що не є реплеєм чи текою
    [few] { $count } перетягнуті файли, що не є реплеями чи теками
    [many] { $count } перетягнутих файлів, що не є реплеями чи теками
   *[other] { $count } перетягнутих файлів, що не є реплеями чи теками
}
ui-messages-log_copied = Скопійовано { $bytes } КБ з { $file } до буфера обміну
ui-messages-log_copy_failed = Не вдалося прочитати файл журналу: { $error }
ui-messages-log_not_found = У { $dir } не знайдено файлу журналу

## stat
stat-damage = Шкода
stat-spotting_damage = Шкода по засвіту
stat-frags = Фраги
stat-raw_xp = Чистий XP
stat-base_xp = Базовий XP
stat-win_rate = Відсоток перемог
stat-personal_rating = Персональний рейтинг
stat-match_contribution = Внесок у бій
stat-capture_points = Очки захоплення
stat-planes_shot_down = Збито літаків
stat-anti_air_damage = Шкода ППО
stat-survival_rate = Відсоток виживання
stat-torpedoes_spotted = Виявлено торпед
stat-avg_pr = Середній PR
stat-avg_prefix = Сер. { $name }
stat-net_credits = Чистий прибуток
stat-gross_credits = Зароблено кредитів
stat-battle_cost = Вартість бою
stat-base_credits = Базові кредити
stat-ship_xp = XP корабля
stat-free_xp = Вільний XP
stat-commander_xp = XP командира

## chart
chart-combined = Загальне
chart-combined_suffix = (Загальне)
chart-rolling_average_suffix = (Ковзне середнє)

## confirm
confirm-open_in_game = Це запустить World of Warships. Продовжити?
confirm-clear_all_session_stats = Це очистить усю статистику сесії. Продовжити?
confirm-set_as_session_stats = Це замінить вашу поточну статистику сесії. Продовжити?

## error
error-file_watcher_creation = Не вдалося створити спостерігач файлів: { $error }
error-replay_dir_watch = Не вдалося відстежувати каталог реплеїв: { $error }

## ui.settings.app
ui-settings-app-check_for_updates = Перевіряти оновлення при запуску
ui-settings-app-enable_logging = Увімкнути журналювання (набуде чинності після перезапуску)
ui-settings-app-enable_logging_tooltip = Записувати журнали налагодження у файл у каталозі даних програми. Корисно для діагностики.
ui-settings-app-data_sharing_mode = Надсилання даних (рангові та випадкові бої)
ui-settings-app-theme = Тема
ui-settings-app-theme_system = Системна
ui-settings-app-theme_dark = Темна
ui-settings-app-theme_light = Світла
ui-settings-app-code_integrity = Блокувати непідписаний код (набуде чинності після перезапуску)
ui-settings-app-code_integrity_tooltip = Забороняє завантажувати код, не підписаний Microsoft, що не пускає до програми оверлеї, засоби захоплення екрана та аудіоутиліти. Вони є частою причиною збоїв і зависань під час рендерингу. Графічні драйвери підписані через Windows і продовжують працювати. Це неможливо вимкнути після початку сесії, тому зміна застосується при наступному запуску. Автоматичний режим пропускає блокування, якщо у вас встановлено сторонній метод введення, який інакше було б заблоковано. Зверніть увагу: інші засоби захисту залишаються активними незалежно від цього параметра; запустіть з --no-hardening, щоб вимкнути їх усі.
ui-settings-app-code_integrity_automatic = Автоматично
ui-settings-app-code_integrity_always = Завжди
ui-settings-app-code_integrity_never = Ніколи
ui-settings-app-language = Мова
ui-settings-app-open_data_dir_tooltip = Відкрити папку даних програми (налаштування, журнали, кешовані дані) у файловому менеджері.
ui-settings-app-proxy_url = HTTP-проксі
ui-settings-app-proxy_url_hint_live = host:port, або залиште порожнім, щоб використовувати системні налаштування проксі

## ui.settings.wows
ui-settings-wows-description = Шлях до встановленого World of Warships
ui-settings-wows-directory_hint = Каталог World of Warships
ui-settings-wows-browse = Огляд...

## ui.settings.wows.cache
ui-settings-wows-cache-heading = Кеш ігрових даних
ui-settings-wows-cache-description = Вивантажені ігрові дані, щоб реплеї старих версій відкривалися
ui-settings-wows-cache-auto_dump = Кешувати ігрові дані для сумісності зі старими повторами
ui-settings-wows-cache-browse = Огляд
ui-settings-wows-cache-open_folder = Відкрити папку
ui-settings-wows-cache-delete_old = Видалити старі версії
ui-settings-wows-cache-stats = Кеш ігрових даних: { $size } у { $count ->
    [one] { $count } версії
    [few] { $count } версіях
    [many] { $count } версіях
   *[other] { $count } версіях
}
ui-settings-wows-cache-check_updates = Перевірити оновлення
ui-settings-wows-cache-actions = Дії з кешем
ui-settings-wows-cache-actions_tooltip = Перевірити оновлення або цілісність кешованих версій
ui-settings-wows-cache-update_all = Оновити все
ui-settings-wows-cache-updates_available = { $count ->
    [one] Для { $count } кешованої збірки доступні новіші дані
    [few] Для { $count } кешованих збірок доступні новіші дані
    [many] Для { $count } кешованих збірок доступні новіші дані
   *[other] Для { $count } кешованих збірок доступні новіші дані
}
ui-settings-wows-cache-validate = Перевірити кеш
ui-settings-wows-cache-repair = Виправити
ui-settings-wows-cache-repair_needed = { $count ->
    [one] { $count } кешована збірка застаріла або пошкоджена
    [few] { $count } кешовані збірки застарілі або пошкоджені
    [many] { $count } кешованих збірок застарілі або пошкоджені
   *[other] { $count } кешованих збірок застарілі або пошкоджені
}

## ui.settings.replay
ui-settings-replay-column_visibility_description = Оберіть, які стовпці гравців відображаються в таблиці результатів реплею. Також можна клацнути правою кнопкою на заголовку будь-якого стовпця.
ui-settings-replay-show_damage_dealt_bar = Показувати смугу завданої шкоди
ui-settings-replay-show_damage_received_bar = Показувати смугу отриманої шкоди
ui-settings-replay-show_nation_flags = Показувати прапори націй
ui-settings-replay-enable_previews = Показувати перегляд мінікарти при наведенні
ui-settings-replay-enable_previews_tooltip = При наведенні на реплей він читається та відтворюється у фоні, щоб створити циклічний перегляд мінікарти. Вимкніть це на повільних носіях.
ui-settings-replay-auto_export_data = Автоекспорт даних
ui-settings-replay-export_path_hint = Каталог автоекспорту даних
ui-settings-replay-export_path_missing = Каталог не існує. Експорт даних до нього неможливий.
ui-settings-replay-index_all_replays = Проіндексувати всі реплеї
ui-settings-replay-current_path = Поточний шлях до реплеїв
ui-settings-replay-hide_test_ship_stats = Приховувати статистику тестових кораблів у списку реплеїв
ui-settings-replay-hide_test_ship_stats_description = Замість показників боїв на тестових кораблях список реплеїв показує NDA
ui-settings-replay-grouping_description = Групувати список реплеїв за датою, за кораблем або не групувати
ui-settings-replay-row_elements_description = Які відомості показує кожен рядок списку реплеїв

## ui.settings.stats
ui-settings-stats-session_scope_description = Які бої враховує статистика сесії: зіграні та додані вручну чи всі бої від запуску програми
ui-settings-stats-card_sections = Розділи картки статистики
ui-settings-stats-card_sections_description = Які розділи показує картка статистики та містить її зображення

## ui.settings.renderer
ui-settings-renderer-suppress_software_encode = Не попереджати про програмне кодування
ui-settings-renderer-suppress_software_encode_description = Починати експорт відео без попередження про те, що GPU-кодувальник відео не знайдено
ui-settings-renderer-layers = Типове відображення
ui-settings-renderer-layers_description = Що показує нове вікно рендерера. Кнопка «Зберегти за замовчуванням» у рендерері теж записує ці параметри.
ui-settings-renderer-own_ship_ranges = Дальності власного корабля
ui-settings-renderer-own_ship_ranges_description = Кола дальності, з якими відкривається корабель гравця, що записав реплей
ui-settings-renderer-export_timing_description = Вмістити експортоване відео в задану тривалість або відтворити бій із заданою швидкістю
ui-settings-renderer-codec_description = Відеокодек, яким кодується експорт. «Авто» обирає найкращий із доступних на цьому комп'ютері.

## ui.settings.tracker
ui-settings-tracker-view_mode = Вигляд поточного бою
ui-settings-tracker-view_mode_description = Скільки відомостей про кожного гравця показує склад поточного бою
ui-settings-tracker-win_rate_mode = Показники поточного бою
ui-settings-tracker-win_rate_mode_description = Чи охоплюють показники у складі весь акаунт гравця, чи лише корабель, на якому він грає

## ui.settings.unpacker
ui-settings-unpacker-output_dir = Каталог для видобування
ui-settings-unpacker-output_dir_description = Куди розпакувальник ресурсів записує видобуті файли

## ui.settings.session
ui-settings-session-display_name = Відображуване ім'я
ui-settings-session-suppress_ip_warning = Не показувати попередження про IP-адресу P2P
ui-settings-session-ip_warning_tooltip = Спільні сесії використовують однорангову мережу. Інші користувачі в сесії можуть бачити вашу IP-адресу.
ui-settings-session-disable_auto_open = Вимкнути автовідкриття вікон сесії
ui-settings-session-auto_open_tooltip = При увімкненні вікна сесії (реплеї, тактичні дошки) не відкриватимуться автоматично. Ви все одно зможете відкрити їх зі спливаючого вікна сесії.

## ui.settings.twitch
ui-settings-twitch-get_token = Отримати токен авторизації
ui-settings-twitch-get_token_tooltip = Ми використовуємо сторінку авторизації Chatterino, оскільки вона надає токен з необхідними дозволами (по суті, токен модератора з правами чату), і це усуває потребу для розробника WoWs Toolkit розміщувати власну сторінку авторизації, яка давала б такий самий результат.
ui-settings-twitch-paste_token_no_token = Вставити токен (токен не задано)
ui-settings-twitch-paste_token_tooltip = Зчитує облікові дані з буфера обміну
ui-settings-twitch-paste_token_valid = Вставити токен (токен дійсний)
ui-settings-twitch-paste_token_unvalidated = Перевірка токена
ui-settings-twitch-paste_token_invalid = Вставити токен (токен недійсний / закінчився)
ui-settings-twitch-paste_token_unavailable = Вставити токен (не вдалося перевірити)
ui-settings-twitch-monitored_channel = Відстежуваний канал (за замовчуванням — свій)
ui-settings-twitch-channel_not_found = На Twitch немає каналу з назвою { $channel }. Замість нього відстежується ваш власний канал.
ui-settings-twitch-not_moderator = Обліковий запис, під яким виконано вхід, не є модератором цього каналу, тому прочитати його чат неможливо.
ui-settings-twitch-signed_in_as = Вхід виконано як { $who }

## ui.replay
ui-replay-copy_bug_report_info = Копіювати інформацію для звіту про помилку
ui-replay-match_age = { $age } тому
ui-replay-listing_caption = Реплеї
ui-replay-loading_game_data_version = Завантаження ігрових даних для { $version }...
ui-replay-spectator = Спостерігач
ui-replay-loading = Завантаження...
ui-replay-preview_loading = Створення перегляду...
ui-replay-preview_no_game_data = Немає даних гри для версії клієнта { $value }
ui-replay-preview_unreadable_because = Не вдалося прочитати цей реплей: { $value }
ui-replay-preview_unwalkable = Не вдалося обробити бій цього реплею: { $value }
ui-replay-preview_unknown_version = Цей реплей повідомляє нечитану версію клієнта: { $value }
ui-replay-preview_no_map = Немає даних карти для { $value }
ui-replay-preview_render_failed = Не вдалося намалювати попередній перегляд: { $value }
ui-replay-preview_panicked = Попередній перегляд зупинився через внутрішню помилку: { $value }
ui-replay-incomplete_results = Неповні результати бою
ui-replay-incomplete_results_tooltip = Реплей ще не містить результатів бою. Дані будуть автоматично перезавантажені після закінчення бою та додавання результатів до реплею.
ui-replay-no_chat = У цьому реплеї не було надіслано повідомлень у чат
ui-replay-chat_copy_all = Копіювати все
ui-replay-chat_save_to_file = Зберегти у файл
ui-replay-chat_save_title = Зберегти чат бою
ui-replay-export_results_title = Експорт результатів
ui-replay-export_chat_save = Чат: зберегти у файл
ui-replay-export_chat_copy = Чат: копіювати
ui-replay-results_exported = Результати експортовано
ui-replay-results-victory = Перемога
ui-replay-results-defeat = Поразка
ui-replay-results-draw = Нічия
ui-replay-chat_saved = Чат збережено до { $path }
ui-replay-chat_save_failed = Чат не збережено: { $error }
ui-replay-team_damage = Шкода по союзниках:{" "}
ui-replay-team_share = { $pct } від суми команди ({ $team })
ui-replay-economics-premium = Преміум акаунт
ui-replay-economics-premium_none = Немає
ui-replay-economics-premium_wargaming = Преміум акаунт Wargaming
ui-replay-economics-premium_warships = Корабельний преміум акаунт
ui-replay-economics-base_credits = Базові кредити
ui-replay-economics-battle_credits = З преміумом
ui-replay-economics-bonuses = Бонуси
ui-replay-economics-compensation = Компенсація
ui-replay-economics-penalty = Штраф
ui-replay-economics-gross_credits = Зароблено кредитів
ui-replay-economics-service = Обслуговування
ui-replay-economics-resupply = Боєприпаси та спорядження
ui-replay-economics-camouflage = Камуфляж
ui-replay-economics-signals = Сигнали
ui-replay-economics-economic_bonuses = Економічні бонуси
ui-replay-economics-doubloons = Витрачено дублонів
ui-replay-economics-battle_cost = Вартість бою
ui-replay-economics-net_credits = Чистий прибуток
ui-replay-economics-base_xp = Базовий XP
ui-replay-economics-ship_xp = XP корабля
ui-replay-economics-free_xp = Вільний XP
ui-replay-economics-commander_xp = XP командира
ui-replay-hide_my_stats = Приховати статистику мого тестового корабля
ui-replay-open_manually = Відкрити файл реплею вручну...
ui-replay-open_directory = Відкрити каталог реплеїв...
ui-replay-search_these_replays = Шукати в цих реплеях
ui-replay-import_constants = Імпортувати файл constants.json...
ui-replay-contributing = Надсилання { $done } з { $total ->
    [one] { $total } реплею
    [few] { $total } реплеїв
    [many] { $total } реплеїв
   *[other] { $total } реплеїв
}
ui-replay-contributed = Надіслано { $sent } з { $total ->
    [one] { $total } реплею
    [few] { $total } реплеїв
    [many] { $total } реплеїв
   *[other] { $total } реплеїв
}
ui-replay-contribute_nothing_shared = Спочатку виберіть у налаштуваннях, чим ділитися
ui-replay-contribute_none_listed = Немає реплеїв для надсилання
ui-replay-contribute_not_ready = Реплеї можна надіслати після завантаження ігрових даних і налаштувань
ui-replay-contribute_already_running = Надсилання вже виконується
ui-replay-auto_export_failed = Не вдалося записати бій: { $error }
ui-replay-auto_exported = Бій експортовано до { $file }
ui-replay-opened_new_battle = Відкрито новий бій: { $battle }
ui-replay-new_battle_listed = Новий бій: { $battle }
ui-replay-results_arrived = Отримано результати бою { $battle }
ui-replay-constants_written = { $count ->
    [one] Завантажено карту результатів для { $count } версії
    [few] Завантажено карти результатів для { $count } версій
    [many] Завантажено карти результатів для { $count } версій
   *[other] Завантажено карти результатів для { $count } версій
}
ui-replay-constants_import_title = Імпорт constants.json
ui-replay-constants_imported = Карту результатів для версії { $build } імпортовано
ui-replay-constants_import_failed = Карту не імпортовано: { $reason }
ui-replay-constants_no_build = Спочатку завантажте версію гри
ui-replay-constants_latest_written = Завантажено найновішу карту результатів
ui-replay-constants_check_failed = Не вдалося перевірити карти результатів: { $reason }
ui-replay-constants_build_label = збірка { $build }
ui-replay-constants_generating = Оновлення ігрових констант для { $version }...
ui-replay-constants_generated = Ігрові константи для { $version } створено за { $seconds } с
ui-replay-constants_generation_failed = Не вдалося оновити ігрові константи для { $version }: { $reason }. { $fallback }
ui-replay-constants_fallback_kept = Використовуються вже збережені для неї константи.
ui-replay-constants_fallback_published = Використовуються константи, опубліковані для збірки { $build }.
ui-replay-constants_fallback_embedded = Використовуються вбудовані константи.
ui-replay-copy_latest_log = Копіювати останній журнал до буфера обміну
ui-replay-load_alt_perspective = Завантажити перспективу іншої команди...
ui-replay-load_alt_perspective_failed = Не вдалося об'єднати реплей: { $error }
ui-replay-not_enough_memory = Недостатньо пам'яті для завантаження даних гри для цього реплею: потрібно { $needed }, доступно { $available }. Закрийте інші програми та відкрийте реплей знову.
ui-replay-load_alt_perspective_limit = Цей бій уже переглядається через { $limit ->
    [one] { $limit } інший запис
    [few] { $limit } інші записи
    [many] { $limit } інших записів
   *[other] { $limit } інших записів
}
ui-replay-consumable_charges_remaining = Залишилось { $remaining } із { $total ->
    [one] { $total } заряду
    [few] { $total } зарядів
    [many] { $total } зарядів
   *[other] { $total } зарядів
}
ui-replay-consumable_charges_unlimited = Використано { $used } (необмежені заряди)
ui-replay-consumable_header_remaining = Залишилось
ui-replay-consumable_header_total = Усього
ui-replay-consumable_charges_infinite = ∞
ui-replay-consumable_sent_to = { $count ->
    [1] Надіслано: { $ship } ({ $player })
   *[other] Надіслано: { $ship } ({ $player }) x{ $count }
}
ui-replay-consumable_received_from = { $count ->
    [1] { $consumable } від { $ship } ({ $player })
   *[other] { $consumable } від { $ship } ({ $player }) x{ $count }
}
ui-replay-sections-supports_received = Отримане спорядження підтримки ({ $total }):
ui-replay-autoload_latest = Автозавантаження останнього реплею
ui-replay-autoload_latest_tooltip = Відкривати бій, щойно гра завершить його запис
ui-replay-anonymize_names = Анонімізувати імена гравців
ui-replay-anonymize_names_tooltip = Показувати згенеровані імена замість імен гравців і тегів кланів. Експорт зберігає справжні імена.
ui-replay-hide_test_ship_stats = Приховувати статистику тестових кораблів
ui-replay-hide_test_ship_stats_tooltip = Показувати NDA замість шкоди, знищень і рейтингів для боїв на тестових кораблях.
ui-replay-show_without_game_data = Показувати реплеї без даних гри
ui-replay-show_without_game_data_tooltip = Показувати реплеї з версій гри, які не встановлено й немає в кеші даних гри. Їх не можна відкрити, доки дані цієї версії не завантажено.
ui-replay-group_win_rate_all_modes = Враховувати всі режими гри у відсотку перемог груп
ui-replay-group_win_rate_all_modes_tooltip = Типово заголовки груп враховують лише випадкові та рангові бої. Якщо увімкнено, враховуються всі режими гри, а відсоток перемог не забарвлюється, оскільки кольори відкалібровано для випадкових боїв.
ui-replay-select_replay = Виберіть реплей
ui-replay-drop_hint = Перетягніть сюди реплей, щоб відкрити його, або теку, щоб показати її реплеї
ui-replay-scanning = Сканування реплеїв...
ui-replay-scanning_count = Читання реплею { $done } з { $total }
ui-replay-no_replays_in = У { $folder } немає реплеїв
ui-replay-listing_failed = Не вдалося отримати список реплеїв: { $reason }
ui-replay-drop_folder_hint = Перетягніть теку у вікно, щоб показати її в окремій вкладці
ui-replay-new_tag = Новий
ui-replay-loading_game_data = Завантаження ігрових даних...
ui-replay-game_data_failed = Не вдалося завантажити ігрові дані: { $error }
ui-replay-group_label = Групування реплеїв
ui-replay-column_filters = Фільтри стовпців
ui-replay-row_elements = Елементи рядка
ui-replay-row_element_personal_rating = Персональний рейтинг
ui-replay-row_element_match_contribution = Внесок у бій
ui-replay-row_element_division = Дивізіон
ui-replay-row_element_twitch = Чат Twitch
ui-replay-row_element_damage = Шкода
ui-replay-row_element_kills = Знищено
ui-replay-row_element_time = Час бою
ui-replay-listing_options = Параметри списку
ui-replay-open = Відкрити
ui-replay-open_file = Відкрити файл реплею...
ui-replay-check_game_data = Перевірити ігрові дані
ui-replay-check_game_data_tooltip = Перевірити ігрові дані, потрібні реплеям у цьому каталозі
ui-replay-close_side_panel = Закрити панель
ui-replay-nda = NDA
ui-replay-chat = Чат
ui-replay-game_chat = Ігровий чат
ui-replay-save_to_file = Зберегти у файл
ui-replay-chat_copied = Чат скопійовано
ui-replay-copy_message = Копіювати повідомлення
ui-replay-actions = Дії
ui-replay-row_actions_hint = Дії з гравцем (або клацніть рядок правою кнопкою)
ui-replay-section_match = Бій
ui-replay-section_export = Експорт
ui-replay-section_debug = Налагодження
ui-replay-timeline = Хронологія бою
ui-replay-row_not_indexed = не проіндексовано
ui-replay-hover_survived = Вижив
ui-replay-hover_sunk = Потоплено
ui-replay-hover_not_indexed = Не проіндексовано
ui-replay-row_kills = { $count ->
    [one] { $count } знищення
    [few] { $count } знищення
    [many] { $count } знищень
   *[other] { $count } знищень
}
ui-replay-row_survived = живий
ui-replay-row_sunk = потоплений
ui-replay-row_division = Дивізіон: { $members }
ui-replay-export_results_json = Результати: JSON
ui-replay-export_results_cbor = Результати: CBOR
ui-replay-export_results_csv = Результати: CSV
ui-replay-timeline_filter_all = Усі
ui-replay-timeline_filter_none = Немає
ui-replay-timeline_search_hint = Пошук корабля або гравця
ui-replay-timeline_no_events = Значущих подій не виявлено.
ui-replay-timeline_no_matches = Жодна подія не відповідає поточному фільтру.
ui-replay-timeline_parsing = Розбір подій...
ui-replay-timeline_failed = Не вдалося отримати хронологію бою: { $error }
ui-replay-timeline_retry = Повторити
ui-replay-timeline_export_tooltip = Стосується подій, видимих після фільтрування.
ui-replay-timeline_copied = Хронологію скопійовано
ui-replay-timeline_event_copied = Подію скопійовано
ui-replay-timeline_saved = Хронологію збережено в { $path }
ui-replay-timeline_save_failed = Не вдалося зберегти хронологію: { $error }
ui-replay-timeline_kind_health_lost = Велика шкода
ui-replay-timeline_kind_death = Знищено
ui-replay-timeline_kind_cap_contested = Точку оспорено
ui-replay-timeline_kind_cap_flipped = Точку захоплено
ui-replay-timeline_kind_cap_being_captured = Точку захоплюють
ui-replay-timeline_kind_radar = Використано радар
ui-replay-timeline_kind_support_consumable = Спорядження підтримки
ui-replay-timeline_kind_advantage = Зміна переваги
ui-replay-timeline_kind_disconnected = Від'єднання

## ui.replay.context
ui-replay-context-open_in_new_tab = Відкрити в новій вкладці
ui-replay-context-copy_cell = Копіювати комірку
ui-replay-context-copy_row = Копіювати рядок
ui-replay-context-copy_table = Копіювати таблицю
ui-replay-context-copy_row_markdown = Копіювати рядок як Markdown
ui-replay-context-copy_table_markdown = Копіювати таблицю як Markdown
ui-replay-context-pin_column = Закріпити стовпець
ui-replay-context-unpin_column = Відкріпити стовпець
ui-replay-context-copied = Скопійовано
ui-replay-context-copy_path = Копіювати шлях
ui-replay-context-copy_replays = { $count ->
    [1] Копіювати реплей
    [one] Копіювати { $count } реплей
    [few] Копіювати { $count } реплеї
    [many] Копіювати { $count } реплеїв
   *[other] Копіювати { $count } реплеїв
}
ui-replay-context-copy_paths = { $count ->
    [1] Копіювати шлях
    [one] Копіювати { $count } шлях
    [few] Копіювати { $count } шляхи
    [many] Копіювати { $count } шляхів
   *[other] Копіювати { $count } шляхів
}
ui-replay-context-show_in_explorer = Показати у провіднику
ui-replay-context-show_replay_controls = Показати керування реплеєм
ui-replay-context-open_in_game = Відкрити у грі
ui-replay-open_in_game-game_running = Закрийте гру, щоб переглянути реплей.
ui-replay-context-render_replay = Рендерити реплей
ui-replay-render = { ui-replay-context-render_replay }
ui-replay-context-set_session_stats = Задати як статистику сесії ({ $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
})
ui-replay-context-add_session_stats = Додати до статистики сесії ({ $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
})
ui-replay-context-render_to_video = { $count ->
    [1] Експорт у відео
    [one] Експорт { $count } реплею у відео
    [few] Експорт { $count } реплеїв у відео
    [many] Експорт { $count } реплеїв у відео
   *[other] Експорт { $count } реплеїв у відео
}
ui-replay-context-render_to_clipboard = { $count ->
    [1] Експорт у буфер обміну
    [one] Експорт { $count } реплею у буфер обміну
    [few] Експорт { $count } реплеїв у буфер обміну
    [many] Експорт { $count } реплеїв у буфер обміну
   *[other] Експорт { $count } реплеїв у буфер обміну
}
ui-replay-context-generate_stats_card = { $count ->
    [one] Створити картку статистики
   *[other] Створити картку статистики (реплеїв: { $count })
}
ui-replay-context-share_on_shipbuilds = Поділитися реплеєм на ShipBuilds

## ui.replay.share
ui-replay-share-description = Реплей завантажується на ShipBuilds.com і рендериться для перегляду всіма, хто має посилання. Анонімізація замінює імена гравців і теги кланів, але не текст повідомлень чату.
ui-replay-share-anonymize = Приховати імена гравців
ui-replay-share-share = Поділитися
ui-replay-share-uploading = Завантаження реплею на ShipBuilds...
ui-replay-share-link_copied = Посилання скопійовано: { $url }
ui-replay-share-render_failed = ShipBuilds не вдалося відрендерити цей реплей. Можливо, його версія гри ще не підтримується.
ui-replay-share-open = Відкрити
ui-replay-share-too_large = Реплей більший за 10 МіБ, які приймає ShipBuilds.
ui-replay-share-unreadable = ShipBuilds не вдалося прочитати реплей: { $reason }
ui-replay-share-rate_limited = ShipBuilds обмежує частоту поширення реплеїв. Спробуйте знову за кілька хвилин.
ui-replay-share-queue_full = Черга рендерингу ShipBuilds заповнена. Спробуйте знову за { $seconds } с.
ui-replay-share-queue_full_later = Черга рендерингу ShipBuilds заповнена. Спробуйте трохи згодом.
ui-replay-share-failed = Не вдалося поділитися реплеєм: { $error }

## ui.replay.column
ui-replay-column-visibility = Видимі стовпці
ui-replay-column-reset_visibility = Повернути типові стовпці
ui-replay-column-none_visible = Немає видимих стовпців гравців.
ui-replay-column-player_name = Ім'я гравця
ui-replay-column-base_xp = Базовий XP
ui-replay-column-ship_name = Назва корабля
ui-replay-column-hits = Влучання
ui-replay-column-heals = Ремонти
ui-replay-column-heals_tooltip = Кількість активацій ремонтної команди, помічених для цього гравця. Може бути неточною для кораблів, не відображених на екрані (тобто ворожих кораблів, які так і не було виявлено).
ui-replay-column-heals_no_repair_tooltip = Цей корабель не має спорядження ремонтної команди.
ui-replay-column-kills = Знищення
ui-replay-column-observed_damage = Спостережена шкода
ui-replay-column-actual_damage = Фактична шкода
ui-replay-column-potential_damage = Потенційна шкода
ui-replay-column-time_lived = Час життя
ui-replay-column-fires = Пожежі
ui-replay-column-floods = Затоплення
ui-replay-column-citadels = Цитаделі
ui-replay-column-crits = Крити
ui-replay-column-received_damage = Отримана шкода
ui-replay-column-distance_traveled = Пройдена відстань
ui-replay-column-skills = Навички
ui-replay-column-personal_rating = PR
ui-replay-column-match_contribution = MC

## ui.rating
ui-rating-personal_rating = Персональний рейтинг
ui-rating-match_contribution = Внесок у бій
ui-rating-versus_average = порівняно із середнім
ui-rating-damage = Шкода
ui-rating-kills = Знищення
ui-rating-wins = Перемога
ui-rating-team_damage_share = Частка шкоди команди
ui-rating-tanking = Відтягнутий вогонь
ui-rating-spotting = Засвіт
ui-rating-objectives = Цілі
ui-rating-anti_air = ППО
ui-rating-torpedo_warnings = Попередження про торпеди
ui-rating-critical_bursts = Критичні залпи
ui-rating-unrated_early_exit = Немає MC: запис завершився раніше за бій
ui-rating-mc_unrated_battle_type = Немає MC: внесок у бій враховується лише у випадкових і рангових боях

## ui.rating.detail
ui-rating-detail-versus_expected = { $actual } при очікуваних { $expected }
ui-rating-detail-wins = Перемог: { $actual } при очікуваних { $expected }
ui-rating-detail-weighted_damage = { $actual } при очікуваних { $expected }, шкода есмінцям і підводним човнам x1.2
ui-rating-detail-team_damage_share = { $share }% шкоди команди по ворогах, рівна частка - { $even }%
ui-rating-detail-tanking = Потенційна шкода: { $potential }, { $class }x від середнього для класу, { $team }x від рівної частки команди
ui-rating-detail-spotting = Шкода по засвіту: { $damage } (середнє для класу { $baseline }), засвічено HP кораблів: { $ships } (середнє { $ships_baseline })
ui-rating-detail-objectives = Очки рахунку: { $capture } за захоплення, { $block } за блокування, { $reset } за збиття захоплення, { $battle_end } за утримання наприкінці, { $hold } за утримання (з коефіцієнтом 1/4)
ui-rating-detail-anti_air_planes = { $strike ->
    [one] { $strike } ударний літак
    [few] { $strike } ударні літаки
    [many] { $strike } ударних літаків
   *[other] { $strike } ударних літаків
}, { $support ->
    [one] { $support } винищувач або розвідник
    [few] { $support } винищувачі та розвідники
    [many] { $support } винищувачів і розвідників
   *[other] { $support } винищувачів і розвідників
}
ui-rating-detail-anti_air_damage = Шкода ППО: { $damage }
ui-rating-detail-torpedo_warnings = { $threatening ->
    [one] Помічено { $threatening } загрозливу торпеду
    [few] Помічено { $threatening } загрозливі торпеди
    [many] Помічено { $threatening } загрозливих торпед
   *[other] Помічено { $threatening } загрозливих торпед
}
ui-rating-detail-critical_bursts = { $count ->
    [one] { $count } критичний залп
    [few] { $count } критичні залпи
    [many] { $count } критичних залпів
   *[other] { $count } критичних залпів
}: { $bursts }. Видно лише для кораблів поблизу гравця, що записував
ui-rating-detail-critical_burst = { $share }% { $ship } за { $seconds } с
ui-rating-detail-critical_burst_at_once = { $share }% { $ship } одразу

## ui.personal_rating
ui-personal_rating-unrated_hover = Персональний рейтинг враховується лише у випадкових і рангових боях.

## ui.rating.basis
ui-rating-basis-static = Статичний
ui-rating-basis-dynamic = Динамічний
ui-rating-basis-static_explained = Статичний: порівняння з фіксованою константою або базовим значенням класу
ui-rating-basis-dynamic_explained = Динамічний: порівняння з очікуваними значеннями wows-numbers або з іншими гравцями цього бою

## ui.replay.group
ui-replay-group-date = Дата
ui-replay-group-ship = Корабель
ui-replay-group-none = Немає

## ui.replay.player
ui-replay-player-hidden_profile = У гравця прихований профіль
ui-replay-player-never_connected = Гравець не підключився до бою
ui-replay-player-disconnected_at = Від'єднання
ui-replay-player-reconnected_at = Повторне під'єднання
ui-replay-player-disconnect_duration = Тривалість
ui-replay-player-reconnect_unknown = Не записано

## ui.replay.build
ui-replay-build-open_shiptool = Відкрити збірку в ShipTool
ui-replay-build-open_in_ship_builder = Відкрити збірку в WoWs SB
ui-replay-build-copy_link = Копіювати посилання на збірку
ui-replay-build-copy_short_link = Копіювати коротке посилання на збірку
ui-replay-build-link_copied = Посилання на збірку скопійовано
ui-replay-build-open_wows_numbers = Відкрити сторінку WoWs Numbers
ui-replay-build-not_spotted = Цей корабель не було виявлено. Інформація про збірку недоступна.

## ui.replay.sections
ui-replay-sections-achievements = Досягнення
ui-replay-sections-ribbons = Стрічки
ui-replay-sections-modules = Модулі:
ui-replay-sections-modules_none = Немає модулів
ui-replay-sections-signals = Сигнали:
ui-replay-sections-loadout = Комплектація:
ui-replay-sections-loadout_none = Немає комплектації
ui-replay-sections-captain_skills = Навички командира:
ui-replay-sections-captain_skills_none = Немає навичок командира
ui-replay-sections-consumables = Спорядження:
ui-replay-sections-fire_chance = Ефективний шанс підпалу
ui-replay-sections-fire_chance_expected = очікувано
ui-replay-sections-fire_chance_fires = { $fires ->
    [one] { $fires } пожежа
    [few] { $fires } пожежі
    [many] { $fires } пожеж
   *[other] { $fires } пожеж
}
ui-replay-sections-fire_chance_eligible_hits = { $hits ->
    [one] { $hits } влучання, що могло її спричинити
    [few] { $hits } влучання, що могли її спричинити
    [many] { $hits } влучань, що могли її спричинити
   *[other] { $hits } влучань, що могли її спричинити
}
ui-replay-sections-fire_chance_ships = по { $ships ->
    [one] { $ships } кораблю-цілі
    [few] { $ships } кораблях-цілях
    [many] { $ships } кораблях-цілях
   *[other] { $ships } кораблях-цілях
}
ui-replay-sections-fire_chance_expected_fires = очікувано пожеж: { $fires }
ui-replay-sections-fire_chance_per_ship = По кожній цілі
ui-replay-sections-fire_chance_no_eligible_hits = немає влучань, що могли спричинити пожежу
ui-replay-sections-fire_chance_formula = Формула шансу підпалу атакуючого
ui-replay-sections-fire_chance_formula_base = базовий burnProb
ui-replay-sections-fire_chance_formula_clamped = обмежено
ui-replay-sections-fire_chance_breakdown = Розбір
ui-replay-sections-fire_chance_shells_fired = { $count ->
    [one] випущений снаряд ОФ
    [few] випущені снаряди ОФ
    [many] випущених снарядів ОФ
   *[other] випущених снарядів ОФ
}
ui-replay-sections-fire_chance_he_hits = { $count ->
    [one] влучання ОФ по кораблю
    [few] влучання ОФ по кораблю
    [many] влучань ОФ по кораблю
   *[other] влучань ОФ по кораблю
}
ui-replay-sections-fire_chance_no_target_ship = { $count ->
    [one] влучання ОФ без прив'язки до корабля-цілі
    [few] влучання ОФ без прив'язки до корабля-цілі
    [many] влучань ОФ без прив'язки до корабля-цілі
   *[other] влучань ОФ без прив'язки до корабля-цілі
}
ui-replay-sections-fire_chance_eligible = могли спричинити пожежу
ui-replay-sections-fire_chance_ribbons = { $count ->
    [one] стрічка SetFire
    [few] стрічки SetFire
    [many] стрічок SetFire
   *[other] стрічок SetFire
}
ui-replay-sections-fire_chance_ribbons_credited = зараховано снаряду
ui-replay-sections-fire_chance_ribbons_uncredited = не зараховано
ui-replay-sections-fire_chance_unattributed_no_burn_state = немає зміни стану горіння для зіставлення
ui-replay-sections-fire_chance_unattributed_already_credited = попередня пожежа вже використала сусіднє влучання
ui-replay-sections-fire_chance_unattributed_secondary_contest = її так само міг спричинити наш власний допоміжний калібр
ui-replay-sections-fire_chance_unattributed_hit_contest = кожне наше сусіднє влучання було неоднозначним з іншим
ui-replay-sections-fire_chance_unattributed_all_excluded = кожне наше сусіднє влучання вже виключено
ui-replay-sections-fire_chance_unattributed_none_could_burn = жодне наше сусіднє влучання не могло спричинити пожежу
ui-replay-sections-fire_chance_unattributed_no_hit = жодне наше влучання не потрапило у вікно часу
ui-replay-sections-fire_chance_not_applicable = ціль уже знищено, не застосовується
ui-replay-sections-fire_chance_copied = Розбір шансу підпалу скопійовано
ui-replay-sections-fire_chance_click_to_copy = Натисніть, щоб скопіювати цей розбір
ui-replay-sections-fire_chance_exclusion_already_burning = секція вже горить
ui-replay-sections-fire_chance_exclusion_victim_build_unknown = збірка цілі невідома, зони пожеж можуть бути об'єднані
ui-replay-sections-fire_chance_exclusion_damage_control_active = активна аварійна команда
ui-replay-sections-fire_chance_exclusion_damage_control_unknown = стан аварійної команди невідомий
ui-replay-sections-fire_chance_exclusion_observation_gap = пропуск у спостереженні
ui-replay-sections-fire_chance_exclusion_consumable_unreliable = модель активації спорядження ненадійна
ui-replay-sections-fire_chance_exclusion_victim_fate_unknown = доля цілі невідома
ui-replay-sections-fire_chance_exclusion_hit_type_does_not_roll = цей тип влучання не дає шансу на пожежу
ui-replay-sections-fire_chance_exclusion_no_geometry = немає геометрії секцій пожежі
ui-replay-sections-fire_chance_exclusion_impact_unplaceable = не вдалося розмістити влучання на кораблі, з яким його зіставлено
ui-replay-sections-fire_chance_exclusion_victim_pose_unknown = позиція цілі в момент влучання невідома
ui-replay-sections-fire_chance_exclusion_ambiguous_hit = неоднозначно з іншим нашим влучанням
ui-replay-sections-damage_events = Події шкоди

## ui.replay.debug
ui-replay-debug-view_raw_metadata = Переглянути необроблені метадані гравця
ui-replay-debug-raw_metadata = Необроблені метадані
ui-replay-debug-raw_results = Сирі результати
ui-replay-debug-mapped_results = Зіставлені результати
ui-replay-debug-player_metadata = Метадані гравця
ui-replay-debug-search = Пошук
ui-replay-debug-previous_match = Попередній збіг (Shift+Enter)
ui-replay-debug-next_match = Наступний збіг (Enter)

## ui.replay.controls
ui-replay-controls-window_title = Керування реплеєм
ui-replay-controls-unavailable = Керування недоступне (commands.scheme.xml не знайдено у файлах гри).

## ui.collab
ui-collab-session = Сесія
ui-collab-starting = Запуск сесії...
ui-collab-session_active = Сесія активна
ui-collab-connected_to_session = Підключено до сесії
ui-collab-session_token = Токен сесії:
ui-collab-toggle_visibility = Перемкнути видимість токена
ui-collab-copy_token = Копіювати токен
ui-collab-token_copied = Токен скопійовано до буфера обміну
ui-collab-copy_web_link = Копіювати вебпосилання
ui-collab-web_link_copied = Вебпосилання скопійовано до буфера обміну
ui-collab-copy_localhost_link = Копіювати посилання localhost
ui-collab-localhost_copied = Посилання localhost скопійовано до буфера обміну
ui-collab-connected_count = { $count } підключено
ui-collab-promote_cohost = Підвищити до співведучого
ui-collab-permissions = Дозволи
ui-collab-lock_annotations = Заблокувати анотації
ui-collab-lock_settings = Заблокувати налаштування
ui-collab-reset_overrides = Скинути перевизначення клієнта
ui-collab-reset_overrides_tooltip = Скинути всі зміни налаштувань відображення клієнта
ui-collab-leave = Покинути
ui-collab-role_host = Ведучий
ui-collab-role_cohost = Співведучий
ui-collab-you = (ви)
ui-collab-display_name = Відображуване ім'я:
ui-collab-display_name_hint = Ваше ім'я...
ui-collab-enter_display_name = Спочатку введіть відображуване ім'я
ui-collab-host_session = Створити сесію
ui-collab-start_session = Почати сесію
ui-collab-join_session = Приєднатися до сесії
ui-collab-paste_and_join = Вставити токен і приєднатися
ui-collab-clipboard_empty = Буфер обміну порожній
ui-collab-invalid_token = Недійсний токен: { $error }
ui-collab-no_runtime = Не вдалося запустити сесію: немає середовища виконання
ui-collab-shared_windows = Спільні вікна
ui-collab-max_boards = Максимум { $count } тактичних дощок відкрито
ui-collab-watching = Перегляд
ui-collab-waiting_for_frames = Очікування даних бою
ui-collab-open = Відкрити
ui-collab-open_for_everyone = Відкрити для всіх
ui-collab-tactics_board = Тактична дошка

## battle
battle-victory = ПЕРЕМОГА
battle-defeat = ПОРАЗКА
battle-draw = НІЧИЯ
battle-battle_starts_in = ДО ПОЧАТКУ БОЮ

## finish_type
finish_type-unknown = Бій завершено
finish_type-extermination = Усі кораблі ворога знищено
finish_type-base_captured = Базу захоплено
finish_type-timeout = Час вичерпано
finish_type-failure = Завдання провалено
finish_type-technical = Технічне завершення
finish_type-score = Досягнуто ліміт очок
finish_type-score_on_timeout = Перевага в очках після закінчення часу
finish_type-pve_success = Завдання виконано
finish_type-pve_failed = Завдання провалено
finish_type-score_zero = Очки вичерпано
finish_type-score_excess = Ліміт очок перевищено

# -- Death causes --

## death_cause
death_cause-unknown = Невідомо ({ $name })
death_cause-artillery = Головний калібр
death_cause-secondaries = Допоміжний калібр
death_cause-torpedo = Торпеди
death_cause-dive_bomber = Бомби
death_cause-aerial_torpedo = Авіаторпеди
death_cause-fire = Пожежа
death_cause-ramming = Таран
death_cause-terrain = Зіткнення з рельєфом
death_cause-flooding = Затоплення
death_cause-mirror = Відбита шкода по союзниках
death_cause-sea_mine = Морська міна
death_cause-special = Особливе
death_cause-depth_charge = Глибинні бомби
death_cause-aerial_rocket = Ракети
death_cause-detonation = Детонація
death_cause-health = Очки боєздатності вичерпано
death_cause-ap_shell = Бронебійний снаряд
death_cause-he_shell = Фугасний снаряд
death_cause-cs_shell = Напівбронебійний снаряд
death_cause-fel = Скверна
death_cause-portal = Портал
death_cause-skip_bombs = Топмачтові бомби
death_cause-sector_wave = Секторна хвиля
death_cause-acid = Кислота
death_cause-laser = Лазер
death_cause-match = Матч
death_cause-timer = Таймер
death_cause-aerial_depth_charge = Авіаційні глибинні бомби
death_cause-event_1 = Зброя події 1
death_cause-event_2 = Зброя події 2
death_cause-event_3 = Зброя події 3
death_cause-event_4 = Зброя події 4
death_cause-event_5 = Зброя події 5
death_cause-event_6 = Зброя події 6
death_cause-missile = Ракета

## ui.replay.kills
ui-replay-kills-destroyed = Знищено кораблів
ui-replay-kills-destroyed_by = Ким знищено
ui-replay-kills-destroyed_no_killer = Знищено

## ui.stats
ui-stats-overview = Огляд
ui-stats-sample_notice = Зразкові дані, а не записані бої
ui-stats-div_all = Усі
ui-stats-div_solo = Соло
ui-stats-div_div = Дивізіон
ui-stats-filters = Фільтри
ui-stats-own_filters = Окремі фільтри для цього графіка
ui-stats-own_filters_tooltip = Звузити цей графік, не змінюючи вміст інших панелей
ui-stats-mode_label = Режим:
ui-stats-clear = Очистити
ui-stats-pr = PR:
ui-stats-mc = MC:
ui-stats-best_frags = Найкращий: { $ship } ({ $count ->
    [one] { $count } знищення
    [few] { $count } знищення
    [many] { $count } знищень
   *[other] { $count } знищень
})
ui-stats-max_damage = Макс. шкода: { $ship } ({ $damage })
ui-stats-total_free_xp = Вільний XP: { $xp }
ui-stats-total_gross_credits = Зароблено кредитів: { $credits }
ui-stats-total_net_credits = Чистий прибуток: { $credits }
ui-stats-copy_markdown = Копіювати як Markdown
ui-stats-copy_image = Копіювати як зображення
ui-stats-copy_image_done = Графік скопійовано до буфера обміну
ui-stats-copy_image_failed = Не вдалося скопіювати графік
ui-stats-copy_csv = Копіювати як CSV
ui-stats-remove_games_hint = Видалити всі ігри на { $ship } (Ctrl+Click для пропуску підтвердження)
ui-stats-settings = Налаштування
ui-stats-options = Параметри
ui-stats-ships = Кораблі
ui-stats-filter_ships = Фільтр кораблів графіка
ui-stats-all_ships = Усі
ui-stats-no_ships = Немає
ui-stats-search_ships = Пошук кораблів...
ui-stats-no_ship_matches = Немає кораблів, що відповідають пошуку
ui-stats-search_statistics = Пошук показників
ui-stats-no_statistic_matches = Немає показників, що відповідають пошуку
ui-stats-ship_selection_count = Вибрано { $selected } з { $total }
ui-stats-all_ships_tooltip = Вибрати всі відповідні кораблі
ui-stats-no_ships_tooltip = Скасувати вибір відповідних кораблів
ui-stats-limit_to_recent = Лише останні бої
ui-stats-limit_to_recent_tooltip = Обмеження діє для кожного корабля в розділах «Кораблі» та «Графіки» і для всіх боїв в «Огляді».
ui-stats-division_label = Дивізіон:
ui-stats-add_chart = Додати графік
ui-stats-clear_tooltip = Забути всі записані бої
ui-stats-clear_failed = Не очищено: { $reason }
ui-stats-clear_ship_confirm = Натисніть ще раз, щоб забути бої цього корабля
ui-stats-copy_table = Копіювати цю таблицю
ui-stats-copied = Скопійовано до буфера обміну
ui-stats-no_games = Немає записаних боїв для поточних фільтрів
ui-stats-nothing_to_plot = Немає даних для графіка за поточними фільтрами
ui-stats-column_ship = Корабель
ui-stats-column_battles = Бої
ui-stats-column_win_rate = Відсоток перемог
ui-stats-column_avg_damage = Сер. шкода
ui-stats-column_avg_frags = Середні фраги
ui-stats-frags = { $count ->
    [one] { $count } фраг
    [few] { $count } фраги
    [many] { $count } фрагів
   *[other] { $count } фрагів
}
ui-stats-statistic = Показник
ui-stats-open_directory_stats = Статистика каталогу
ui-stats-open_directory_stats_tooltip = Відкрити статистику для всіх реплеїв у цьому каталозі та його підкаталогах
ui-stats-directory_stats_unavailable = Ігрові дані ще завантажуються
ui-stats-directory_reading_task = Читання реплеїв для статистики каталогу...
ui-stats-directory_walking = Пошук реплеїв...
ui-stats-directory_scanning = Перевірка { $done } з { $total ->
    [one] { $total } реплею...
    [few] { $total } реплеїв...
    [many] { $total } реплеїв...
   *[other] { $total } реплеїв...
}
ui-stats-directory_reading = Читання { $done } з { $total ->
    [one] { $total } реплею...
    [few] { $total } реплеїв...
    [many] { $total } реплеїв...
   *[other] { $total } реплеїв...
}
ui-stats-directory_reload = Перезавантажити
ui-stats-directory_reload_tooltip = Прочитати реплеї цього каталогу знову
ui-stats-open_search_stats_tooltip = Відкрити статистику для всіх реплеїв, що відповідають цьому запиту
ui-stats-search_reading_task = Читання реплеїв для статистики пошуку...
ui-stats-search_reload_tooltip = Виконати запит знову та прочитати знайдені реплеї
ui-stats-search_all_replays = Усі реплеї
ui-stats-directory_skipped = { $count ->
    [one] Пропущено { $count } реплей
    [few] Пропущено { $count } реплеї
    [many] Пропущено { $count } реплеїв
   *[other] Пропущено { $count } реплеїв
}
ui-stats-directory_skipped_detail =
    Не читаються: { $unreadable }
    Немає ігрових даних для їхньої версії: { $missing_build }
    Немає результатів бою: { $no_results }
ui-stats-chart = Графік
ui-stats-combine_ships = Об'єднати кораблі
ui-stats-running_average = Ковзне середнє
ui-stats-value_labels = Підписи значень
ui-stats-reset_view = Скинути вигляд
ui-stats-keep_current_layout = Зберегти поточне розташування
ui-stats-session_title = Статистика сесії
ui-stats-session_manual = Вручну
ui-stats-session_since_opened = Із запуску застосунку
ui-stats-session_manual_tooltip = Сесія містить зіграні бої та реплеї, які ви задали або додали зі списку реплеїв. Вона зберігається між запусками.
ui-stats-session_since_opened_tooltip = Сесія містить усі бої, що почалися о { $time } або пізніше, коли було запущено застосунок. Ваша ручна сесія зберігається й повернеться після перемикання на «Вручну».
ui-stats-session_battles = { $count ->
    [one] { $count } бій
    [few] { $count } бої
    [many] { $count } боїв
   *[other] { $count } боїв
}
ui-stats-session_chip_manual = Сесія: { $battles }
ui-stats-session_chip_since = Сесія з { $time }: { $battles }
ui-stats-session_empty_title = У цій сесії ще немає боїв
ui-stats-session_empty_manual = Зіграні бої додаються до сесії після завершення. Також можна задати або додати реплеї через меню списку реплеїв.
ui-stats-session_empty_since = Бої, що почалися після { $time }, додаються до сесії після завершення.
ui-stats-session_set_add_unavailable = Сесія містить бої з { $time }. Перемкніться на «Вручну», щоб задати або додати реплеї.
ui-stats-clear_unavailable_since = Сесія із запуску застосунку не зберігається. Перемкніться на «Вручну», щоб очистити збережену сесію.
ui-stats-charts_save_failed = Налаштування графіків не збережено: { $reason }
ui-stats-layout_save_failed = Розташування графіків не збережено: { $reason }
ui-stats-axis_game = Бій
ui-stats-chart_hover_game = Бій { $number }, { $time }
ui-stats-series_average = { $stat } (середнє)
ui-stats-series_running = { $stat } (ковзне)
ui-stats-series_more = +{ $count } ще
ui-stats-mode_random = Випадкові
ui-stats-mode_ranked = Рангові
ui-stats-mode_other = Інші
ui-stats-win_rate_rated_only = Відсоток перемог враховує лише випадкові та рангові бої
ui-stats-win_rate_breakdown_line = { $mode }: { $rate } (боїв: { $battles })
ui-stats-matches = Бої
ui-stats-column_time = Час
ui-stats-column_mode = Режим
ui-stats-column_result = Результат
ui-stats-keep_game = Враховувати цей бій у статистиці
ui-stats-leave_out_game = Виключити цей бій зі статистики
ui-stats-leave_out_ship = Виключити всі бої на { $ship }
ui-stats-leave_out_ship_hint = Виключити { $ship } зі статистики
ui-stats-keep_all_games = Враховувати всі бої
ui-stats-keep_all_games_tooltip = Знову враховувати всі вручну виключені бої
ui-stats-left_out_only = Лише виключені
ui-stats-match_count = { $shown } з { $total ->
    [one] { $total } бою
    [few] { $total } боїв
    [many] { $total } боїв
   *[other] { $total } боїв
}, виключено: { $left_out }
ui-stats-no_matches = Немає боїв, що відповідають поточним фільтрам
ui-stats-search_matches = Пошук за кораблем...
ui-stats-ship_filter_tooltip = Виберіть, які кораблі враховуються в статистиці
ui-stats-keep_ships_tooltip = Враховувати всі відповідні кораблі
ui-stats-leave_out_ships_tooltip = Виключити всі відповідні кораблі зі статистики
ui-stats-dates = Дати
ui-stats-all_dates = Усі дати
ui-stats-clear_dates = Показати всі дати
ui-stats-games_left_out = { $count ->
    [one] Виключено { $count } бій
    [few] Виключено { $count } бої
    [many] Виключено { $count } боїв
   *[other] Виключено { $count } боїв
}
ui-stats-reset_filters = Скинути фільтри
ui-stats-reset_filters_tooltip = Показати всі бої: без ліміту, періоду, загону, режиму та виключених кораблів і боїв

## ui.stats.card
ui-stats-card-no_selection = Спочатку виберіть реплеї для картки у списку реплеїв.
ui-stats-card-no_game_data = Реплеї не можна прочитати, доки не завантажено дані гри.
ui-stats-card-reading = Читання боїв для картки статистики: { $done } з { $total }
ui-stats-card-read_failed = Не вдалося прочитати бої для картки статистики: { $reason }
ui-stats-card-dialog_title = Картка статистики
ui-stats-card-title_label = Заголовок
ui-stats-card-copy = Копіювати як зображення
ui-stats-card-copy_section = Копіювати цей розділ як зображення
ui-stats-card-copied = Картку статистики скопійовано в буфер обміну
ui-stats-card-copy_failed = Не вдалося скопіювати картку статистики: { $reason }
ui-stats-card-save = Зберегти як PNG
ui-stats-card-save_title = Зберегти картку статистики
ui-stats-card-saved = Картку статистики збережено до { $path }
ui-stats-card-save_failed = Не вдалося зберегти картку статистики: { $reason }
ui-stats-card-close = Закрити
ui-stats-card-nothing_shown = Увімкніть розділ, щоб він з'явився тут.
ui-stats-card-battles = Бої
ui-stats-card-default_title = { $kind } { $dates }
ui-stats-card-date_range = { $first } - { $last }
ui-stats-card-battle_count = { $count ->
    [one] { $count } бій
    [few] { $count } бої
    [many] { $count } боїв
   *[other] { $count } бою
}
ui-stats-card-section-overview = Огляд
ui-stats-card-section-endings = Як завершувалися бої
ui-stats-card-section-lengths = Тривалість боїв
ui-stats-card-section-players = Гравці
ui-stats-card-section-trades = Розмін HP
ui-stats-card-section-ships = За кораблями
ui-stats-card-section-tiers = За рівнями
ui-stats-card-section-classes = За класами
ui-stats-card-section-nations = За націями
ui-stats-card-section-maps = За картами
ui-stats-card-section-opponents = Клани суперника
ui-stats-card-section-battles = Бої
ui-stats-card-total_battles = Бої
ui-stats-card-wins_label = Перемоги
ui-stats-card-losses_label = Поразки
ui-stats-card-draws_label = Нічиї
ui-stats-card-count_share = { $count } ({ $share })
ui-stats-card-avg_damage = Сер. шкода
ui-stats-card-avg_frags = Сер. фраги
ui-stats-card-avg_base_xp = Сер. базовий XP
ui-stats-card-avg_spotting = Сер. шкода по засвіту
ui-stats-card-avg_potential = Сер. потенційна шкода
ui-stats-card-survival_rate = Вижив
ui-stats-card-stomps = Розгроми
ui-stats-card-stomps_hint = Перемоги, що завершилися протягом { $minutes } хв від початку бою.
ui-stats-card-stomped = Розгромлені
ui-stats-card-stomped_hint = Поразки, що завершилися протягом { $minutes } хв від початку бою.
ui-stats-card-close_wins = Напружені перемоги
ui-stats-card-close_losses = Напружені поразки
ui-stats-card-close_hint = Вирішені за лімітом очок або за часом за різниці між командами не більше { $points } очок, або вирішені інакше, коли до кінця лишалося не більше { $seconds } с.
ui-stats-card-ending-elimination = Знищення команди
ui-stats-card-ending-points_limit = Досягнуто ліміту очок
ui-stats-card-ending-timeout = Перевага за очками після закінчення часу
ui-stats-card-ending-points_depleted = Очки скінчилися
ui-stats-card-ending-base_captured = Базу захоплено
ui-stats-card-ending-other = Інше
ui-stats-card-ending-unknown = Невідомо
ui-stats-card-length_min = Найкоротший
ui-stats-card-length_median = Медіана
ui-stats-card-length_mode = Найчастіша
ui-stats-card-length_mode_value = { $minute }-{ $next } хв
ui-stats-card-length_mode_hint = { $count ->
    [one] { $count } бій завершився в цю хвилину.
    [few] { $count } бої завершилися в цю хвилину.
    [many] { $count } боїв завершилися в цю хвилину.
   *[other] { $count } бою завершилися в цю хвилину.
}
ui-stats-card-length_max = Найдовший
ui-stats-card-tier = Рівень { $tier }
ui-stats-card-hp_ratio = { $ratio }x
ui-stats-card-column-ending = Завершення
ui-stats-card-column-wins = Перемоги
ui-stats-card-column-share_of_wins = Частка перемог
ui-stats-card-column-losses = Поразки
ui-stats-card-column-share_of_losses = Частка поразок
ui-stats-card-column-player = Гравець
ui-stats-card-column-battles = Бої
ui-stats-card-column-recorded = Записано
ui-stats-card-column-avg_damage = Сер. шкода
ui-stats-card-column-avg_spotting = Сер. засвіт
ui-stats-card-column-avg_potential = Сер. потенційна
ui-stats-card-column-hp_dealt = Завдано / власні HP
ui-stats-card-column-hp_received = Отримано / власні HP
ui-stats-card-column-enemies_damaged = Влучено суперників
ui-stats-card-column-target_classes = Шкода за класами цілей
ui-stats-card-column-clan = Клан
ui-stats-card-column-result = Результат
ui-stats-card-column-map = Карта
ui-stats-card-column-ship = Корабель
ui-stats-card-column-tier = Рівень
ui-stats-card-column-class = Клас
ui-stats-card-column-nation = Нація
ui-stats-card-column-length = Тривалість
ui-stats-card-column-damage = Шкода
ui-stats-card-column-win_rate = Відсоток перемог
ui-stats-card-result_win = П
ui-stats-card-result_loss = Пр
ui-stats-card-result_draw = Н
ui-stats-card-result_unknown = ?
ui-stats-card-class_short-carrier = АВ
ui-stats-card-class_short-battleship = ЛК
ui-stats-card-class_short-cruiser = КР
ui-stats-card-class_short-destroyer = ЕМ
ui-stats-card-class_short-submarine = ПЧ
ui-stats-card-more_rows = +{ $count } ще
ui-stats-card-note_unreported = { $count ->
    [one] { $count } бій зіграно у версії без результатів бою; його шкода, фраги, засвіт і XP не враховуються.
    [few] { $count } бої зіграно у версії без результатів бою; їхні шкода, фраги, засвіт і XP не враховуються.
    [many] { $count } боїв зіграно у версії без результатів бою; їхні шкода, фраги, засвіт і XP не враховуються.
   *[other] { $count } бою зіграно у версії без результатів бою; їхні шкода, фраги, засвіт і XP не враховуються.
}
ui-stats-card-note_undecided = { $count ->
    [one] { $count } бій не має записаного результату.
    [few] { $count } бої не мають записаного результату.
    [many] { $count } боїв не мають записаного результату.
   *[other] { $count } бою не мають записаного результату.
}
ui-stats-card-note_no_results = { $count ->
    [one] { $count } реплей без результатів бою (вихід до кінця або бій не завершено) не враховується.
    [few] { $count } реплеї без результатів бою (вихід до кінця або бій не завершено) не враховуються.
    [many] { $count } реплеїв без результатів бою (вихід до кінця або бій не завершено) не враховуються.
   *[other] { $count } реплею без результатів бою (вихід до кінця або бій не завершено) не враховуються.
}
ui-stats-card-note_missing_build = { $count ->
    [one] { $count } реплей із версії гри, для якої тут немає даних гри, не враховується.
    [few] { $count } реплеї з версій гри, для яких тут немає даних гри, не враховуються.
    [many] { $count } реплеїв з версій гри, для яких тут немає даних гри, не враховуються.
   *[other] { $count } реплею з версій гри, для яких тут немає даних гри, не враховуються.
}
ui-stats-card-note_unreadable = { $count ->
    [one] { $count } реплей не вдалося прочитати, він не враховується.
    [few] { $count } реплеї не вдалося прочитати, вони не враховуються.
    [many] { $count } реплеїв не вдалося прочитати, вони не враховуються.
   *[other] { $count } реплею не вдалося прочитати, вони не враховуються.
}
ui-stats-card-note_merged = { $count ->
    [one] Об'єднано { $count } додатковий запис уже врахованого бою.
    [few] Об'єднано { $count } додаткові записи вже врахованих боїв.
    [many] Об'єднано { $count } додаткових записів уже врахованих боїв.
   *[other] Об'єднано { $count } додаткового запису вже врахованих боїв.
}
ui-stats-card-note_unmeasured = { $count ->
    [one] { $count } бій не має записаної тривалості.
    [few] { $count } бої не мають записаної тривалості.
    [many] { $count } боїв не мають записаної тривалості.
   *[other] { $count } бою не мають записаної тривалості.
}
ui-stats-card-note_players = Кожен гравець, який записав бій, і його співкланівці в тій самій команді. «Записано» — кількість боїв, записаних гравцем.
ui-stats-card-note_not_reported = Прочерк позначає показник, якого немає в результатах бою.
ui-stats-card-note_trades = Завдана й отримана шкода у кратних початкових HP гравця, за результатами бою.
ui-stats-card-note_no_targets = Шкода за окремими цілями була відсутня в результатах для { $count } з { $total } боїв гравців.
ui-stats-card-note_unnamed_opponents = { $count ->
    [one] У { $count } бою не було єдиного клану суперника.
    [few] У { $count } боях не було єдиного клану суперника.
    [many] У { $count } боях не було єдиного клану суперника.
   *[other] У { $count } бою не було єдиного клану суперника.
}

## ui.stats.table
ui-stats-table-min = Мін
ui-stats-table-max = Макс
ui-stats-table-total = Усього
ui-stats-table-average = Середнє
ui-stats-chart_line = Лінійний
ui-stats-chart_bar = Стовпчастий

## ui.player_tracker
ui-player_tracker-populate_from_replays = Заповнити дані з реплеїв
ui-player_tracker-find_matches = Знайти бої
ui-player_tracker-open_wows_numbers = Відкрити на wows-numbers
ui-player_tracker-open_shipbuilds = Відкрити збірки на shipbuilds
ui-player_tracker-subtab_players = Гравці
ui-player_tracker-filter_hint = Фільтр за гравцем або кланом...
ui-player_tracker-time_period = Період
ui-player_tracker-allies = Союзники
ui-player_tracker-enemies = Противники
ui-player_tracker-live_no_directory = Задайте каталог World of Warships, щоб відстежувати бої
ui-player_tracker-live_checking = Перевірка поточного бою...
ui-player_tracker-live_none = Немає поточного бою
ui-player_tracker-live_loading_build = Завантаження даних кораблів цієї версії; назви та класи з'являться після завершення.
ui-player_tracker-live_build_load_failed = Не вдалося завантажити ігрові дані цього бою: { $reason }
ui-player_tracker-session_matches = Бої сесії
ui-player_tracker-session_match_none = Оберіть бій сесії
ui-player_tracker-session_match_ship = { $time } - { $ship }
ui-player_tracker-session_match_latest = Останній бій - { $match_label }
ui-player_tracker-session_matches_hint = Бої зберігаються, доки ви не закриєте програму.
ui-player_tracker-waiting_for_index = Очікування індексу реплеїв
ui-player_tracker-loading_clans = Завантаження кланів...
ui-player_tracker-loading_players = Завантаження гравців...
ui-player_tracker-index_failed = Не вдалося прочитати індекс: { $reason }
ui-player_tracker-no_players = Немає проіндексованих гравців за цей період
ui-player_tracker-note_not_saved = Не збережено: { $reason }
ui-player_tracker-subtab_current_match = Поточний бій
ui-player_tracker-encounters_hover = Помічено { $total ->
    [one] { $total } раз
    [few] { $total } рази
    [many] { $total } разів
   *[other] { $total } разів
} усього, { $range } за обраний період. Востаннє: { $last }.
ui-player_tracker-never_encountered = Раніше не траплявся
ui-player_tracker-copy_wg_id = Натисніть, щоб скопіювати WG ID
ui-player_tracker-copied_wg_id = Скопійовано WG ID { $id }
ui-player_tracker-aliases_hover = Також відомий як: { $names }
ui-player_tracker-notes_hint = Нотатки про цього гравця
ui-player_tracker-nickname_hint = Псевдонім, що показується замість ігрового імені
ui-player_tracker-real_name_hover = Ігрове ім'я: { $name }
ui-player_tracker-annotation_title = Псевдонім і нотатка для { $name }
ui-player_tracker-set_nickname = Задати псевдонім...
ui-player_tracker-change_nickname = Змінити псевдонім...
ui-player_tracker-clear_nickname = Прибрати псевдонім
ui-player_tracker-add_note = Додати нотатку...
ui-player_tracker-edit_note = Змінити нотатку...
ui-player_tracker-save_annotation = Зберегти
ui-player_tracker-arena_count = { $count ->
    [one] записано { $count } бій
    [few] записано { $count } бої
    [many] записано { $count } боїв
   *[other] записано { $count } боїв
}
ui-player_tracker-last_encountered_exact = Остання зустріч { $timestamp }
ui-player_tracker-subtab_clans = Клани
ui-player_tracker-clan_no_data = Зустрічей з кланами ще не записано.
ui-player_tracker-find_clan_matches = Знайти бої зі згадкою цього тегу. В індексі немає окремого поля клану, тому імена гравців із цим тегом теж збігатимуться.
ui-player_tracker-clan_sightings_hover = { $range } з них припадає на обраний період.
ui-player_tracker-clan_member_matches = помічено в { $count ->
    [one] { $count } бою
    [few] { $count } боях
    [many] { $count } боях
   *[other] { $count } боях
}
ui-player_tracker-show_division_mates = Показувати напарників по дивізіону
ui-player_tracker-show_division_mates_hover = Враховувати бої, які ви зіграли в дивізіоні. Вимкнено за замовчуванням, адже тих гравців ви зустріли там лише тому, що самі їх запросили. Інші бої проти тих самих гравців враховуються завжди.
ui-player_tracker-seen_in_twitch_chat = Помічений у чаті Twitch
ui-player_tracker-seen_in_twitch_chat_hover = Показувати лише гравців, чиє ім'я збіглося з логіном із чату Twitch під час бою з вами.
ui-player_tracker-twitch_seen_hover = Помічений у чаті Twitch як { $logins } у { $count ->
    [one] { $count } бою
    [few] { $count } боях
    [many] { $count } боях
   *[other] { $count } боях
} з вами
ui-player_tracker-win_rate_overall = Загалом
ui-player_tracker-win_rate_ship = Корабель
ui-player_tracker-view_compact = Компактний
ui-player_tracker-view_detailed = Детальний
ui-player_tracker-ship_stats = Статистика корабля
ui-player_tracker-stats_mode_random = Статистика випадкових боїв
ui-player_tracker-stats_mode_random_hover = Відсоток перемог, бої, шкода та показники кораблів узято з випадкових боїв гравців, а не з боїв цього типу.
ui-player_tracker-stats_resolving = Читання складу бою...
ui-player_tracker-roster_unavailable = Не вдалося прочитати склад бою з реплею
ui-player_tracker-stats_fetching = Отримання статистики гравців...
ui-player_tracker-stats_unavailable = Статистика недоступна: { $reason }
ui-player_tracker-stats_rate_limited = Обмеження частоти запитів, повтор через { $minutes } хв
ui-player_tracker-stats_hidden = Профіль цього гравця прихований
ui-player_tracker-stats_no_data = Немає статистики для цього гравця
ui-player_tracker-stats_unplayed_ship = На цьому кораблі боїв не записано
ui-player_tracker-pr_overall_hover = PR акаунта по всіх кораблях
ui-player_tracker-pr_ship_hover = PR на цьому кораблі
ui-player_tracker-win_rate_hover_line = { $label }: { $rate } за { $count ->
    [one] { $battles } бій
    [few] { $battles } бої
    [many] { $battles } боїв
   *[other] { $battles } боїв
}
ui-player_tracker-win_rate_hover_line_damage = { $label }: { $rate } за { $count ->
    [one] { $battles } бій
    [few] { $battles } бої
    [many] { $battles } боїв
   *[other] { $battles } боїв
}, середня шкода { $damage }
ui-player_tracker-team_average_win_rate = Сер. WR: { $rate }
ui-player_tracker-team_players = { $count ->
    [one] { $count } гравець
    [few] { $count } гравці
    [many] { $count } гравців
   *[other] { $count } гравців
}
ui-player_tracker-debug_replay_picker = Налагодження: вважати реплей поточним боєм
ui-player_tracker-debug_replay_picker_hover = Завантажує склад команд завершеного реплею в цю вкладку, щоб перевірити шлях отримання статистики поза боєм.
ui-player_tracker-debug_replay_none = Оберіть реплей

## ui.player_tracker.column
ui-player_tracker-column-win_rate = WR
ui-player_tracker-column-personal_rating = PR
ui-player_tracker-column-battles = Бої
ui-player_tracker-column-avg_damage = Шкода
ui-player_tracker-column-encounters = Помічено
ui-player_tracker-column-clan = Клан
ui-player_tracker-column-player_name = Ім'я гравця
ui-player_tracker-column-total_encounters = Усього зустрічей
ui-player_tracker-column-encounters_in_range = Зустрічей за період
ui-player_tracker-column-last_encountered = Остання зустріч
ui-player_tracker-column-members = Учасники
ui-player_tracker-column-matches = Бої
ui-player_tracker-column-sightings = Появи

## ui.player_tracker.period
ui-player_tracker-period-past_hour = За останню годину
ui-player_tracker-period-past_six_hours = За останні 6 годин
ui-player_tracker-period-past_day = За останні 24 години
ui-player_tracker-period-past_week = За останній тиждень
ui-player_tracker-period-past_month = За останній місяць
ui-player_tracker-period-all_time = За весь час

## ui.twitch
ui-twitch-possible_name = Можливе ім'я на стрімі: { $name }
ui-twitch-seen_minutes = Помічено через { $minutes } хвилин після початку бою
ui-twitch-click_to_copy = Натисніть, щоб скопіювати
ui-twitch-copied = Скопійовано { $name }
ui-twitch-history = Помічений у чаті Twitch у попередніх боях як { $logins }: { $count ->
    [one] { $count } бій
    [few] { $count } бої
    [many] { $count } боїв
   *[other] { $count } бою
}
ui-twitch-history_not_now = Не помічений у чаті цього бою.

## ui.renderer
ui-renderer-preparing_export = Підготовка експорту...
ui-renderer-encoding = Кодування
ui-renderer-muxing = Мультиплексування

## ui.renderer.advantage
ui-renderer-advantage-breakdown = Розбір переваги
ui-renderer-advantage-team_eliminated = Команду знищено
ui-renderer-advantage-score_projection = Прогноз очок
ui-renderer-advantage-fleet_power = Потужність флоту
ui-renderer-advantage-strategic_threat = Стратегічна загроза
ui-renderer-advantage-total = Разом
ui-renderer-advantage-hp_incomplete = Дані HP/кораблів неповні. Показано лише фактори очок

## ui.renderer.player_card
ui-renderer-player_card-close = Закрити
ui-renderer-pin-pin = Закріпити фокус
ui-renderer-pin-unpin = Відкріпити фокус
ui-renderer-player_card-empty = Для цього гравця нічого не записано.
ui-renderer-player_card-shows = Вміст картки
ui-renderer-player_card-events = Події
ui-renderer-player_card-build = Збірка
ui-renderer-player_card-build_missing = Збірку цього гравця не записано.
ui-renderer-player_card-build_hidden = Збірки ворогів показуються після об’єднання з реплеєм їхньої команди.
ui-renderer-player_card-captain = Командир: { $name }
ui-renderer-aim-target = Цілиться в { $ship } ({ $player })
ui-renderer-aim-no_target = Біля точки прицілювання немає кораблів
ui-renderer-aim-locked = Захоплено
ui-renderer-aim-estimated = Оцінено за точкою прицілювання
ui-renderer-aim-distance = Точка прицілювання за { $km } км
ui-renderer-player_event-consumable = Використано: { $consumable }
ui-renderer-player_event-support_sent = Надіслано { $consumable } кораблю { $ship } ({ $player })
ui-renderer-player_event-support_received = Отримано { $consumable } від { $ship } ({ $player })
ui-renderer-support-from = від { $ship } ({ $player })
ui-renderer-support-remaining = залишилось { $seconds } с
ui-renderer-support-no_limit = Без обмеження часу
ui-renderer-player_event-kill = Знищено { $ship } ({ $player })
ui-renderer-player_event-death = Знищений кораблем { $ship } ({ $player })
ui-renderer-player_event-death_unattributed = Знищений
ui-renderer-player_event-heavy_damage = Втрачено { $hp } ОМ ({ $percent }%)
ui-renderer-player_event-health_left = Залишилось { $left } / { $max } ОМ
ui-renderer-player_event-cap_entered = Увійшов до { $cap }
ui-renderer-player_event-cap_captured = Захопив { $cap }

## ui.renderer.context
ui-renderer-context-show_trail = Показати слід
ui-renderer-context-disable_other_trails = Вимкнути всі інші сліди
ui-renderer-context-ranges = Дальності
ui-renderer-context-detection = Виявлення
ui-renderer-context-main_battery = Головний калібр
ui-renderer-context-secondary = Допоміжний калібр
ui-renderer-context-torpedo = Торпеди
ui-renderer-context-radar = Радар
ui-renderer-context-hydro = Гідроакустика
ui-renderer-context-enable_all = Увімкнути все
ui-renderer-context-disable_all = Вимкнути все
ui-renderer-context-disable_other_ranges = Вимкнути всі інші дальності
ui-renderer-context-enable_all_ranges = Увімкнути дальності всіх кораблів
ui-renderer-context-realtime_armor = Показати броню в реальному часі
ui-renderer-context-show_events = Показати події
ui-renderer-context-show_build = Показати збірку

## ui.renderer.controls
ui-renderer-controls-jump_to_start = Перейти до початку
ui-renderer-controls-previous_event = Попередня подія (Shift+Left)
ui-renderer-controls-back_10s = Назад 10 с (Left)
ui-renderer-controls-forward_10s = Вперед 10 с (Right)
ui-renderer-controls-next_event = Наступна подія (Shift+Right)
ui-renderer-controls-jump_to_end = Перейти до кінця
ui-renderer-controls-speed = Швидкість відтворення

## ui.renderer.settings
ui-renderer-settings-title = Параметри відображення
ui-renderer-settings-ship_settings = Налаштування кораблів
ui-renderer-settings-trail_settings = Налаштування слідів
ui-renderer-settings-map_settings = Налаштування карти
ui-renderer-settings-hud_settings = Налаштування HUD
ui-renderer-settings-self_ship_ranges = Дальності власного корабля
ui-renderer-settings-hp_bars = Смуги HP
ui-renderer-settings-armament = Озброєння
ui-renderer-settings-dead_ships = Знищені кораблі
ui-renderer-settings-dead_ship_names = Назви знищених кораблів
ui-renderer-settings-player_names = Імена гравців
ui-renderer-settings-ship_ranges = Дальності кораблів
ui-renderer-settings-ship_names = Назви кораблів
ui-renderer-settings-camera_direction = Напрямок башт
ui-renderer-settings-heat_trail = Тепловий слід
ui-renderer-settings-speed_trails = Сліди швидкості
ui-renderer-settings-dead_ship_trails = Сліди знищених кораблів
ui-renderer-settings-buildings = Будівлі
ui-renderer-settings-capture_points = Точки захоплення
ui-renderer-settings-consumables = Спорядження
ui-renderer-settings-submarine_surveillance = Спостереження підводних човнів
ui-renderer-settings-submarine_status = Батарея та глибина підводних човнів
ui-renderer-settings-pingers = Імпульси гідролокатора підводних човнів
ui-renderer-settings-planes = Літаки
ui-renderer-settings-smoke = Димова завіса
ui-renderer-settings-torpedoes = Торпеди
ui-renderer-settings-tracers = Трасери
ui-renderer-settings-battle_result = Результат бою
ui-renderer-settings-buff_counters = Лічильники підсилень
ui-renderer-settings-chat_label = Чат
ui-renderer-settings-kill_feed = Стрічка знищень
ui-renderer-settings-score_label = Рахунок
ui-renderer-settings-score_timers = Таймери очок
ui-renderer-settings-animations = Анімації
ui-renderer-settings-team_advantage = Перевага команди
ui-renderer-settings-team_rosters = Склади команд
ui-renderer-settings-stats_panel = Панель статистики
ui-renderer-settings-timer = Таймер
ui-renderer-settings-export_settings = Налаштування експорту
ui-renderer-settings-prefer_cpu = Віддавати перевагу CPU-кодувальнику
ui-renderer-settings-prefer_cpu_tooltip = Використовувати програмний (CPU) кодувальник замість GPU для експорту відео
ui-renderer-settings-include_pre_battle = Включати передбойову фазу
ui-renderer-settings-include_pre_battle_tooltip = Включати появу кораблів і зворотний відлік до початку бою в експортоване відео
ui-renderer-settings-export_timing = Таймінг відео
ui-renderer-settings-export_timing_length = Підігнати під тривалість
ui-renderer-settings-export_timing_speed = Швидкість
ui-renderer-settings-export_timing_result_speed = Відтворюється приблизно на { $speed }x
ui-renderer-settings-export_timing_result_length = Тривалість відео: { $length }
ui-renderer-settings-codec = Кодек
ui-renderer-settings-codec_auto = Авто
ui-renderer-settings-save_defaults = Зберегти за замовчуванням
ui-renderer-settings-save_defaults_done = Збережено як типові параметри для нових рендерів
ui-renderer-settings-save_defaults_failed = Не вдалося зберегти типові параметри
ui-renderer-settings-event_timeline = Шкала подій

## ui.unpacker
ui-unpacker-assets_bin = Assets.bin
ui-unpacker-loading_assets = Завантаження assets.bin...
ui-unpacker-load_failed = Не вдалося завантажити: { $error }
ui-no_game_dir-title = Каталог гри не задано
ui-no_game_dir-choose = Обрати каталог гри
ui-no_game_dir-unpacker = Вкажіть каталог World of Warships, щоб переглядати його файли.
ui-no_game_dir-ships = Вкажіть каталог World of Warships, щоб завантажити кораблі.
ui-unpacker-no_game_data = Дані гри не завантажено. Вкажіть каталог World of Warships у налаштуваннях.
ui-unpacker-filter_files = Фільтр файлів...
ui-unpacker-search_in_files = Пошук у файлах
ui-unpacker-search_hint = Пошук у файлах...
ui-unpacker-path_filter_hint = Фільтр шляху (напр. *.xml)
ui-unpacker-queue_all_files = Додати всі файли до черги
ui-unpacker-view_as_json = Переглянути як JSON
ui-unpacker-extract_as_json = Видобути як JSON
ui-unpacker-view_contents = Переглянути вміст
ui-unpacker-version = Версія:
ui-unpacker-decode_prototypes = Декодувати прототипи як JSON
ui-unpacker-decode_prototypes_tooltip = Декодувати підтримувані прототипи Assets.bin (.visual, .model, .mfm) у JSON при видобуванні
ui-unpacker-extraction_queue = Черга видобування
ui-unpacker-collapse_folders = Згорнути дерево тек
ui-unpacker-expand_folders = Розгорнути дерево тек
ui-unpacker-clear_all = Очистити все
ui-unpacker-browse = Огляд
ui-unpacker-output_dir_hint = Каталог виведення...
ui-unpacker-remove_from_queue = Видалити з черги
ui-unpacker-queue_folder = Додати всю папку до черги
ui-unpacker-queue_file = Додати файл до черги
ui-unpacker-extraction_output = Розпакувати до
ui-unpacker-queue_empty = Позначте файл або теку в списку, щоб додати до черги
ui-unpacker-packages = Пакети
ui-unpacker-item_count = { $count ->
    [one] { $count } елемент
    [few] { $count } елементи
    [many] { $count } елементів
   *[other] { $count } елементів
}
ui-unpacker-search_title = Пошук: { $query }
ui-unpacker-search_in = у { $source }
ui-unpacker-image_decode_failed = Не вдалося декодувати зображення: { $reason }
ui-unpacker-find = Знайти
ui-unpacker-find_previous = Попередній збіг
ui-unpacker-find_next = Наступний збіг
ui-unpacker-find_close = Закрити пошук
ui-unpacker-find_count = { $current } з { $total }
ui-unpacker-find_none = Немає збігів
ui-unpacker-find_match_case = Враховувати регістр
ui-unpacker-queue = Черга
ui-unpacker-reveal_in_tree = Показати в дереві пакетів
ui-unpacker-hit_offset = за зміщенням { $offset }
ui-unpacker-queued_count = У черзі: { $count }
ui-unpacker-counting_files = Підрахунок файлів...
ui-unpacker-extracting = Розпакування { $done } з { $total }
ui-unpacker-extract_failed = Помилка розпакування: { $reason }
ui-unpacker-extracted = Розпаковано { $count ->
    [one] { $count } файл
    [few] { $count } файли
    [many] { $count } файлів
   *[other] { $count } файлів
}
ui-unpacker-cancelled = Скасовано після { $count ->
    [one] { $count } файлу
    [few] { $count } файлів
    [many] { $count } файлів
   *[other] { $count } файлів
}
ui-unpacker-extract = { $count ->
    [0] Розпакувати
    [one] Розпакувати { $count } елемент
    [few] Розпакувати { $count } елементи
    [many] Розпакувати { $count } елементів
   *[other] Розпакувати { $count } елементів
}
ui-unpacker-choose_directory = Спочатку виберіть каталог для розпакування
ui-unpacker-dump_parameters = Експортувати GameParams
ui-unpacker-dump_parameters_tooltip = Експортувати GameParams.data цієї версії
ui-unpacker-load_a_build = Спочатку завантажте версію
ui-unpacker-parameters_written = Параметри записано
ui-unpacker-save_parameters_title = Зберегти параметри гри
ui-unpacker-prototype_written = Прототип записано
ui-unpacker-whole_tree = Усе дерево
ui-unpacker-base_only = Лише базові параметри

## ui.unpacker.column
ui-unpacker-column-name = Назва
ui-unpacker-column-size = Розмір
ui-unpacker-column-type_col = Тип

## ui.armor
ui-armor-load_settings = Завантажте дані гри в налаштуваннях, щоб використовувати перегляд броні.
ui-armor-load_failed = Не вдалося завантажити дані корабля: { $error }
ui-armor-empty = Порожньо
ui-armor-mirror_cameras = Дзеркалити камери
ui-armor-sync_options = Синхронізація параметрів
ui-armor-show_armor_by_default = Показувати броню за замовчуванням
ui-armor-sync_tooltip = Синхронізувати видимість броні/корпусу та накладки відображення (центр корабля, ватерлінія, кільця камери) між усіма панелями
ui-armor-common_settings = Загальні налаштування
ui-armor-tier_filter = Рівні з { $lowest } по { $highest }
ui-armor-fortifications = Укріплення
ui-armor-show_hidden_ships = Показати приховані кораблі
ui-armor-show_hidden_ships_tooltip = Показувати й кораблі, які список пропускає, наприклад кланову оренду
ui-armor-compare_split = Порівняти в новій панелі
ui-armor-open_in_new_tab = Відкрити в новій вкладці
ui-armor-export_model = Експортувати модель корабля
ui-armor-export_disclaimer = Ці 3D-моделі та текстури є інтелектуальною власністю Wargaming, і будь-яке використання цих моделей має відповідати законодавству вашої країни.
ui-armor-export_button = Експорт
ui-armor-hull_toggle = Корпус
ui-armor-splash_tooltip = Перемкнути видимість зон сплешу
ui-armor-show_hidden = Показати приховані
ui-armor-show_hidden_tooltip = Перемкнути видимість (можливо) прихованих панелей
ui-armor-gaps = Зазори
ui-armor-gaps_tooltip = Підсвітити граничні ребра, де бронеплити не з'єднуються (можливі зазори)
ui-armor-display = Відображення
ui-armor-marker_opacity = Прозорість маркерів
ui-armor-export_tooltip = Експортувати модель корабля у файл OBJ
ui-armor-pen_check = Перевірка пробиття
ui-armor-trajectory = Траєкторія
ui-armor-trajectory_range = Дальність
ui-armor-trajectory_clear = Очистити все
ui-armor-arc_heading = Траєкторія { $number }
ui-armor-arc_summary = { $hits ->
    [one] { $hits } влучання
    [few] { $hits } влучання
    [many] { $hits } влучань
   *[other] { $hits } влучань
}, { $armor } мм на { $range } км
ui-armor-arc_delete = Видалити цю траєкторію
ui-armor-arc_isolate_plates = Ізолювати плити
ui-armor-arc_isolate_plates_tooltip = Показати лише бронеплити, які перетнула ця траєкторія
ui-armor-arc_isolate_zones = Ізолювати зони
ui-armor-arc_isolate_zones_tooltip = Показати всі частини бронезон, у які увійшла ця траєкторія
ui-armor-arc_simulation_caveat = Ця симуляція базується на даних, отриманих зворотною розробкою, і може не збігатися з розрахунком балістики в грі.
ui-armor-arc_no_shell = Снаряд не задано; перетнуті плити показано без нього
ui-armor-arc_detonated_in = Підрив усередині: { $zone }
ui-armor-arc_detonated_past_armor = Підрив за всією бронею
ui-armor-arc_ricochet = Рикошет від { $plate }
ui-armor-arc_shatter = Непробиття: { $plate }
ui-armor-arc_stopped = Зупинено на { $plate }
ui-armor-arc_overpen = Наскрізне пробиття
ui-armor-arc_overpen_unarmed = Наскрізне пробиття (підривник не зведено)
ui-armor-arc_plate_unknown = незаписана плита
ui-armor-angle_good = менше 30 град
ui-armor-angle_mid = від 30 до 45 град
ui-armor-angle_bad = понад 45 град
ui-armor-trajectory_ship = Корабель:
ui-armor-trajectory_select_ship = Оберіть корабель
ui-armor-trajectory_ship_tooltip = Оберіть корабель, снаряд якого використовується для траєкторії
ui-armor-trajectory_no_ship = Додайте корабель у розділі «Кораблі», щоб робити постріли
ui-armor-trajectory_shell = Снаряд:
ui-armor-trajectory_select_shell = Оберіть снаряд
ui-armor-trajectory_shell_tooltip = Оберіть снаряд для симуляції траєкторій
ui-armor-continue_ricochet = Продовжити після рикошету
ui-armor-splash_mode = Сплеш
ui-armor-splash_no_data = Немає даних про сплеш для цього корабля
ui-armor-splash_no_shells = Додайте корабель зі снарядами HE/SAP до списку порівняння
ui-armor-splash_tooltip_mode = Натисніть на броню для візуалізації об'єму шкоди від сплешу HE
ui-armor-select_ship = Оберіть корабель зі списку
ui-armor-all_btn = Усі
ui-armor-none_btn = Немає
ui-armor-opaque = Непрозорий
ui-armor-upgrade = Модернізація:
ui-armor-camo_none = Стоковий (немає)
ui-armor-camo_group_universal = Універсальні камуфляжі
ui-armor-camo_group_expendable = Витратні камуфляжі
ui-armor-camo_group_other = Інші камуфляжі
ui-armor-show_armor_thickness = Показати легенду товщини броні
ui-armor-plate_edges = Краї плит
ui-armor-waterline = Ватерлінія
ui-armor-camera_rings = Кільця камери
ui-armor-realtime_readout = { $health } HP  -  { $hits ->
    [one] { $hits } влучання
    [few] { $hits } влучання
    [many] { $hits } влучань
   *[other] { $hits } влучань
}
ui-armor-show_camera_rings = Показати кільця камери
ui-armor-camera_fov = Кут огляду камери
ui-armor-camera_height = Висота камери
ui-armor-show_camera_zoom_path = Показати шлях зуму
ui-armor-zoom_path_regular_fov = Звичайний кут огляду
ui-armor-zoom_path_max_fov = Макс. кут огляду
ui-armor-camera_perspective = Перспектива камери
ui-armor-perspective_fov = Кут огляду
ui-armor-perspective_projection = Проєкція
ui-armor-perspective_proj_game = Ігрова
ui-armor-perspective_proj_center = Через центр
ui-armor-ship_center = Центр корабля
ui-armor-grid = Сітка
ui-armor-length_marks = Позначки довжини
ui-armor-length_readout = Довжина { $length }, ширина { $beam }
ui-armor-length_metres = { $value } м
ui-armor-length_centimetres = { $value } см
ui-armor-filter_options = Фільтр налаштувань...
ui-armor-filter_zones = Фільтр зон...
ui-armor-filter_parts = Фільтр частин...
ui-armor-tree_matches = Збігів: { $count }
ui-armor-tree_no_matches = Немає збігів
ui-armor-no_matching_options = Немає налаштувань, що відповідають фільтру
ui-armor-opacity = Прозорість
ui-armor-opaque_hull = Непрозорий корпус
ui-armor-lighting = Підсвічування корпусу
ui-armor-lighting_enabled = Увімкнути підсвічування
ui-armor-lighting_preset_ingame = У грі
ui-armor-lighting_preset_flat = Рівномірне
ui-armor-lighting_preset_studio = Студійне
ui-armor-lighting_flat = Рівномірне (фонове)
ui-armor-lighting_intensity = Інтенсивність світла
ui-armor-lighting_azimuth = Азимут світла
ui-armor-lighting_elevation = Висота світла
ui-armor-lighting_rim = Контурне підсвічування
ui-armor-lighting_specular = Відзеркалення
ui-armor-lighting_shininess = Блиск
ui-armor-lighting_key_color = Колір основного світла
ui-armor-lighting_ambient_color = Колір фонового світла
ui-armor-zero_mm_plates = Плити 0 мм
ui-armor-armor_opacity = Прозорість броні
ui-armor-ballistic_disclaimer = Балістичні результати ґрунтуються на зворотній розробці/оцінках роботи симуляції
ui-armor-roll = Крен
ui-armor-section = Розріз
ui-armor-reset_plates = Скинути плити
ui-armor-armor_options = Броня
ui-armor-no_ship_loaded = Корабель не завантажено
ui-armor-lod = LOD:
ui-armor-lod_highest = 0 (найвищий)
ui-armor-camouflage = Камуфляж
ui-armor-ships = Кораблі
ui-armor-compare = Порівняти
ui-armor-compare_tooltip = Відкрити нову панель порівняння або клацніть корабель правою кнопкою, щоб порівняти саме його
ui-armor-mirror_cameras_tooltip = Рухати камери всіх панелей разом
ui-armor-show_armor_by_default_tooltip = Відкривати моделі з видимою бронею замість корпусу
ui-armor-xray_highlight = Рентгенівське підсвічування при наведенні у вікні перегляду
ui-armor-xray_always = Завжди
ui-armor-xray_while_held = Під час утримання { $key }
ui-armor-xray_off = Вимк.
ui-armor-stack_panes = Панелі одна над одною
ui-armor-stack_panes_tooltip = Розташувати панелі порівняння одна над одною, а не поруч
ui-armor-viewports = Області перегляду
ui-armor-options_panel = Панель параметрів
ui-armor-options_pane = Панель { $number } з { $count }
ui-armor-splash_boxes = Зони сплешу
ui-armor-cast_here_hint = Утримуючи { $key }, клацніть, щоб випустити снаряд сюди
ui-armor-trajectory_next_cast = Наступний постріл
ui-armor-arc_pick_hint = Клацніть мітку, щоб змінити її траєкторію.
ui-armor-arc_marker_tooltip = Траєкторія { $number }. Клацніть, щоб змінити. Клацніть правою кнопкою, щоб видалити.
ui-armor-zone_toggle_tooltip = Показує або приховує всі плити цієї зони. Утримуйте { $key }, щоб показати лише цю зону.
ui-armor-mode_solo_zone = лише зона
ui-armor-mode_cast_trajectory = випустити траєкторію
ui-armor-loading_catalog = Завантаження каталогу кораблів...
ui-armor-legend_collapse = Згорнути
ui-armor-legend_hide = Сховати легенду
ui-armor-armor_thickness_title = Товщина броні
ui-armor-initializing = Ініціалізація 3D-вікна...
ui-armor-init_failed = Не вдалося ініціалізувати вікно перегляду броні: { $reason }
ui-armor-loading_named_ship = Завантаження { $ship }...
ui-armor-options = Параметри

## ui.armor.compass
ui-armor-compass-north = Пн
ui-armor-compass-east = Сх
ui-armor-compass-south = Пд
ui-armor-compass-west = Зх

## ui.armor.realtime
ui-armor-realtime-incoming_fire = Вхідний вогонь
ui-armor-realtime-attacker_filter = Фільтр атакуючих
ui-armor-realtime-all_enemies = Усі вороги
ui-armor-realtime-show_secondaries = Показати допоміжне озброєння
ui-armor-realtime-seek_to_salvo = Перейти до залпу
ui-armor-realtime-no_data = Дані про снаряди більше недоступні
ui-armor-realtime-sim_agrees = Симуляція збігається
ui-armor-realtime-sim_unchecked = { $count ->
    [one] Не вдалося симулювати { $count } снаряд
    [few] Не вдалося симулювати { $count } снаряди
    [many] Не вдалося симулювати { $count } снарядів
   *[other] Не вдалося симулювати { $count } снарядів
}
ui-armor-realtime-sim_rng_zone = Зона випадковості ({ $angle } град. у { $from }-{ $to })
ui-armor-realtime-sim_disagrees = Симуляція: { $sim } / Сервер: { $server }
ui-armor-realtime-no_armor_hit = Бронеплити не уражено
ui-armor-realtime-tracked = Відстежено { $salvos ->
    [one] { $salvos } залп
    [few] { $salvos } залпи
    [many] { $salvos } залпів
   *[other] { $salvos } залпів
}, { $shells ->
    [one] { $shells } снаряд
    [few] { $shells } снаряди
    [many] { $shells } снарядів
   *[other] { $shells } снарядів
}
ui-armor-realtime-nothing_landed = По цьому кораблю ще нічого не влучило
ui-armor-realtime-shells = { $count }x
ui-armor-realtime-salvo_shell = { $caliber } мм { $shell }
ui-armor-realtime-salvo_range = { $km } км
ui-armor-realtime-unknown_attacker = Корабель { $id }
ui-armor-realtime-server_outcome = Сервер: { $outcome }
ui-armor-realtime-not_cast = Цей снаряд неможливо простежити крізь корпус: його політ або положення корабля не записано
ui-armor-realtime-pick_hint = Натисніть на залп або снаряд, щоб простежити його крізь корпус

## ui.armor.plates
ui-armor-plates-heading = Уражені плити ({ $count })
ui-armor-plates-arrival = { $velocity } м/с при влучанні, { $time } с польоту, кут падіння { $fall } град.
ui-armor-plates-overmatch = Оверматч: бронепробиття { $penetration } мм при { $velocity } м/с
ui-armor-plates-penetrated = Пробиває: { $penetration } мм проти { $effective } мм приведеної броні при { $velocity } м/с
ui-armor-plates-ricochet = Рикошет при { $angle } град.
ui-armor-plates-shatter = Руйнується: { $penetration } мм проти { $effective } мм приведеної броні
ui-armor-plates-fuse_armed = Підривник зведено
ui-armor-plates-detonation = Вибух усередині { $zone }, { $distance } м після плити #{ $number }
ui-armor-plates-detonation_past_armor = Вибух за всією бронею, { $distance } м після плити #{ $number }
ui-armor-plates-flat_penetrates = { $ammo } пробиває: { $penetration } мм проти { $thickness } мм
ui-armor-plates-flat_shatters = { $ammo } не пробиває: { $penetration } мм проти { $thickness } мм
ui-armor-plates-server_angle = сервер { $angle } град.

## advantage
advantage-absolute = Абсолютна
advantage-strong = Сильна
advantage-moderate = Помірна
advantage-weak = Слабка
renderer-roster-allies = Союзники
renderer-roster-enemies = Супротивники
renderer-roster-alive = { $alive } / { $total } у строю
renderer-roster-ping = ПІНГ { $hits }

## ui.search
ui-search-edit_value = Змінити значення
ui-search-add_filter = Додати фільтр
ui-search-pill_select = Вибрати
ui-search-pill_deselect = Скасувати вибір
ui-search-pill_group_all = Групувати через «і»
ui-search-pill_group_any = Групувати через «або»
ui-search-pill_ungroup = Розгрупувати
ui-search-pill_negate = Заперечити
ui-search-pill_flip_connector = Змінити і/або
ui-search-pill_delete = Видалити
ui-search-invalid_value = Неприпустиме значення фільтра. Виправте його або натисніть Escape, щоб скасувати.
ui-search-bar-context_value = Значення
ui-search-bar-context_preset = Шаблон
ui-search-bar-context_match = Бій
ui-search-bar-context_roster = Склад
ui-search-bar-clear_selection = Зняти виділення
ui-search-match_count_truncated = боїв: { $count }+
ui-search-outcome_win = Перемога
ui-search-outcome_loss = Поразка
ui-search-outcome_draw = Нічия
ui-search-outcome_unknown = Невідомо
ui-search-bool_true = так
ui-search-bool_false = ні
ui-search-match_count = { $count ->
    [one] { $count } бій
    [few] { $count } бої
    [many] { $count } боїв
   *[other] { $count } боїв
}
ui-search-row_actions_hint = Дії з реплеєм (або клацніть рядок правою кнопкою)
ui-search-looking_up_values = Пошук значень...
ui-search-type_a_query = Введіть запит і натисніть Enter
ui-search-parse_failed = Не вдалося розібрати запит: { $reason }
ui-search-searching = Пошук...
ui-search-failed = Помилка пошуку: { $reason }
ui-search-no_matches = Збігів немає
ui-search-game_mode_gap_hint = { $count ->
    [one] { $count } проіндексований бій не має записаного режиму гри. Виконайте переіндексацію всіх реплеїв у налаштуваннях, щоб заповнити його.
    [few] { $count } проіндексовані бої не мають записаного режиму гри. Виконайте переіндексацію всіх реплеїв у налаштуваннях, щоб заповнити їх.
    [many] { $count } проіндексованих боїв не мають записаного режиму гри. Виконайте переіндексацію всіх реплеїв у налаштуваннях, щоб заповнити їх.
   *[other] { $count } проіндексованих боїв не мають записаного режиму гри. Виконайте переіндексацію всіх реплеїв у налаштуваннях, щоб заповнити їх.
}
ui-search-open_missing = Файл реплею більше не існує
ui-search-free_text = містить "{ $text }"
ui-search-quant_any = будь-хто
ui-search-quant_none = ніхто
ui-search-quant_ge = { $n } або більше
ui-search-quant_eq = рівно { $n }
ui-search-quant_le = щонайбільше { $n }
ui-search-quant_gt = більше ніж { $n }
ui-search-quant_lt = менше ніж { $n }
ui-search-quant_ne = не { $n }
ui-search-scope_self = У мене
ui-search-scope_ally = У союзника
ui-search-scope_enemy = У ворога
ui-search-scope_div = У дивізіоні

## ui.search.suggest
ui-search-suggest-preset_divmate_test_ship = Хтось у моєму дивізіоні грав на тестовому кораблі
ui-search-suggest-preset_no_enemy_cv = Без ворожого авіаносця
ui-search-suggest-preset_all_enemies_died = Усіх ворогів знищено
ui-search-suggest-preset_high_damage_enemies = 3 або більше ворогів понад 100 тис.
ui-search-suggest-preset_stream_sniper = Є стрім-снайпер
ui-search-suggest-preset_i_survived = Я вижив
ui-search-suggest-preset_i_disconnected = Я від'єднався
ui-search-suggest-my_damage = У мене шкода
ui-search-suggest-enemy_ship = У ворога корабель
ui-search-suggest-allied_ship = У союзника корабель
ui-search-suggest-player_in_match = Гравець був у бою
ui-search-suggest-someone_in_division = Хтось у моєму дивізіоні
ui-search-suggest-scope_self = У мене
ui-search-suggest-scope_ally = У союзника
ui-search-suggest-scope_enemy = У ворога
ui-search-suggest-scope_division = У дивізіоні
ui-search-suggest-scope_anyone = У будь-кого

## ui.search.field
ui-search-field-outcome = Результат
ui-search-field-map = Карта
ui-search-field-class = Клас
ui-search-field-tier = Рівень
ui-search-field-date = Дата
ui-search-field-player_present = Гравець
ui-search-field-group = Група реплеїв
ui-search-field-stat_damage = Шкода
ui-search-field-stat_kills = Знищення
ui-search-field-stat_spotting = Засвіт
ui-search-field-stat_potential = Потенційна шкода
ui-search-field-stat_received = Отримана шкода
ui-search-field-stat_planes_killed = Збито літаків
ui-search-field-stat_anti_air_damage = Шкода ППО
ui-search-field-stat_pr = PR
ui-search-field-rating = Рейтинг
ui-search-field-stat_survived = Вижив
ui-search-field-stat_disconnected = Від'єднався
ui-search-field-game_type = Тип гри
ui-search-field-game_mode = Режим гри
ui-search-field-match_group = Група боїв
ui-search-field-build = Збірка
ui-search-field-results_available = Результати доступні
ui-search-field-relation = Відношення
ui-search-field-division = Дивізіон
ui-search-field-name = Ім'я
ui-search-field-clan = Клан
ui-search-field-realm = Сервер
ui-search-field-ship = Корабель
ui-search-field-ship_index = Індекс корабля
ui-search-field-nation = Нація
ui-search-field-test_ship = Тестовий корабель
ui-search-field-base_credits = Базові кредити
ui-search-field-gross_credits = Зароблено кредитів
ui-search-field-battle_cost = Вартість бою
ui-search-field-net_credits = Чистий прибуток
ui-search-field-ship_xp = XP корабля
ui-search-field-free_xp = Вільний XP
ui-search-field-stream_sniper = Стрім-снайпер
ui-search-field-sniper_login = Логін снайпера на Twitch

## ui.search.op
ui-search-op-contains = містить
ui-search-op-equals = дорівнює
ui-search-op-not_equals = не дорівнює
ui-search-op-eq = =
ui-search-op-ne = !=
ui-search-op-gt = >
ui-search-op-ge = >=
ui-search-op-lt = <
ui-search-op-le = <=
ui-search-op-is = є
ui-search-op-is_not = не є
ui-search-op-is_set = задано
ui-search-op-is_not_set = не задано

## ui.search.value
ui-search-value-relation_self = Я
ui-search-value-relation_ally = Союзник
ui-search-value-relation_enemy = Ворог
ui-search-value-division_mine = Мій
ui-search-value-division_any = Будь-який
ui-search-value-division_none = Немає
ui-search-value-class_air_carrier = Авіаносець
ui-search-value-class_battleship = Лінкор
ui-search-value-class_cruiser = Крейсер
ui-search-value-class_destroyer = Есмінець
ui-search-value-class_submarine = Підводний човен
ui-search-value-class_auxiliary = Допоміжний
ui-search-value-rating_bad = Погано
ui-search-value-rating_below_average = Нижче середнього
ui-search-value-rating_average = Середньо
ui-search-value-rating_good = Добре
ui-search-value-rating_very_good = Дуже добре
ui-search-value-rating_great = Чудово
ui-search-value-rating_unicum = Унікум
ui-search-value-rating_super_unicum = Супер-унікум
ui-search-value-game_mode_test = Тестовий
ui-search-value-game_mode_standard = Стандартний
ui-search-value-game_mode_singlebase = Одна база
ui-search-value-game_mode_domination = Перевага
ui-search-value-game_mode_tutorial = Навчання
ui-search-value-game_mode_megabase = Мегабаза
ui-search-value-game_mode_forts = Форти
ui-search-value-game_mode_standard_domination = Стандартна перевага
ui-search-value-game_mode_epicenter = Епіцентр
ui-search-value-game_mode_assault_defense = Штурм і оборона
ui-search-value-game_mode_pve = PVE
ui-search-value-game_mode_arms_race = Гонка озброєнь
ui-search-value-game_mode_epicenter_ring = Кільце епіцентру
ui-search-value-game_mode_anti_standard = Антистандартний
ui-search-value-game_mode_attack_defense = Атака і оборона
ui-search-value-game_mode_torpedo_beat = Торпедний ритм
ui-search-value-game_mode_team_battle_royale = Командна королівська битва
ui-search-value-game_mode_escape_to_portal = Втеча до порталу
ui-search-value-game_mode_domination_asymm = Асиметрична перевага
ui-search-value-game_mode_key_battle = Ключовий бій
ui-search-value-game_mode_portal_2021 = Портал 2021
ui-search-value-game_mode_team_battle_royale_2021 = Командна королівська битва 2021
ui-search-value-game_mode_convoy_event = Конвой (подія)
ui-search-value-game_mode_convoy_airship = Конвой: дирижабль
ui-search-value-game_mode_two_teams_battle_royale = Королівська битва двох команд
ui-search-value-game_mode_pinata_event = Піньята (подія)
ui-search-value-game_mode_respawns = Відродження
ui-search-value-game_mode_respawns_sectors = Відродження: сектори

## ui.search.column
ui-search-column-date = Дата
ui-search-column-map = Карта
ui-search-column-mode = Режим
ui-search-column-ship = Ваш корабель
ui-search-column-result = Результат
ui-search-column-damage = Шкода
ui-search-column-kills = Знищення
ui-search-column-pr = PR
ui-search-column-mc = MC

## ui.settings.index
ui-settings-index-heading = Індекс реплеїв
ui-settings-index-description = Записи для пошуку по кожному реплею у вашому каталозі
ui-settings-index-build = Побудувати індекс
ui-settings-index-rebuild = Переіндексувати все
ui-settings-index-rebuild_hint = Прочитати кожен реплей знову, щоб виправити рядки, які старіший розбір обробив неправильно. «Побудувати індекс» читає лише відсутнє.
ui-settings-index-progress = Прочитано { $done } з { $total }, не вдалося: { $failed }
ui-settings-index-progress_skipped = Прочитано { $done } з { $total }, уже наявні: { $skipped }, не вдалося: { $failed }
ui-settings-index-built = Проіндексовано { $indexed ->
    [one] { $indexed } реплей
    [few] { $indexed } реплеї
    [many] { $indexed } реплеїв
   *[other] { $indexed } реплеїв
}, не вдалося прочитати: { $failed }
ui-settings-index-built_with_skipped = Проіндексовано { $indexed ->
    [one] { $indexed } реплей
    [few] { $indexed } реплеї
    [many] { $indexed } реплеїв
   *[other] { $indexed } реплеїв
}, { $skipped ->
    [one] { $skipped } уже був в індексі
    [few] { $skipped } уже були в індексі
    [many] { $skipped } уже були в індексі
   *[other] { $skipped } уже були в індексі
}, не вдалося прочитати: { $failed }

## ui.settings
ui-settings-loading = Завантаження налаштувань...
ui-settings-load_failed = Не вдалося завантажити налаштування
ui-settings-not_set = (не задано)

## ui.settings.panel
ui-settings-panel-mcp = Сервер MCP
ui-settings-panel-local_api = Локальний API
ui-settings-panel-open = Відкрити налаштування
ui-settings-panel-search_placeholder = Пошук налаштувань
ui-settings-panel-count = { $count ->
    [one] { $count } налаштування
    [few] { $count } налаштування
    [many] { $count } налаштувань
   *[other] { $count } налаштувань
}
ui-settings-panel-no_matches = Немає налаштувань, що відповідають запиту
ui-settings-panel-close = Закрити налаштування
ui-settings-panel-in_error = { $name }: налаштування потребує уваги
ui-settings-panel-general = Загальні
ui-settings-panel-appearance = Зовнішній вигляд
ui-settings-panel-game = World of Warships
ui-settings-panel-replays = Реплеї
ui-settings-panel-collaboration = Спільна робота
ui-settings-panel-twitch = Twitch
ui-settings-panel-renderer = Рендерер реплеїв
ui-settings-panel-language_description = Мова інтерфейсу
ui-settings-panel-data_sharing_description = Що надсилається на ShipBuilds.com після рангових і випадкових боїв
ui-settings-panel-code_integrity_description = Чи можна завантажувати в цю програму код, не підписаний Microsoft
ui-settings-panel-check_for_updates_description = Перевіряти наявність нової версії під час кожного запуску програми
ui-settings-panel-data_folder = Тека даних програми
ui-settings-panel-theme_description = Кольори інтерфейсу. Наведіть вказівник на варіант для попереднього перегляду.
ui-settings-panel-zoom_description = Розмір усього тексту й елементів керування
ui-settings-panel-zoom = Масштаб
ui-settings-panel-zoom_shortcuts = { $zoom_in } збільшує, { $zoom_out } зменшує, { $reset } повертає 1x
ui-settings-panel-zoom_changed = Масштаб: { $factor }x
ui-settings-panel-cache_directory = Каталог кешу
ui-settings-panel-cache_directory_description = Де зберігаються кешовані збірки
ui-settings-panel-cached_builds = Кешовані збірки
ui-settings-panel-current_path_description = Останній відкритий файл реплею
ui-settings-panel-show_damage_dealt_bar_description = Відображати смугу типів шкоди під завданою шкодою в таблиці гравців реплею
ui-settings-panel-show_damage_received_bar_description = Відображати смугу типів шкоди під отриманою шкодою в таблиці гравців реплею
ui-settings-panel-show_nation_flags_description = Відображати прапор нації кожного корабля в таблиці гравців реплею
ui-settings-panel-auto_export_description = Записувати дані кожного бою у файл у вибраному форматі та каталозі
ui-settings-panel-display_name_description = Ім'я, яке бачать інші учасники сеансу
ui-settings-panel-get_token_description = Відкрити сторінку входу, що видає токен чату
ui-settings-panel-token = Токен входу
ui-settings-panel-monitored_channel_description = Канал для стеження. Залиште порожнім, щоб стежити за власним.
ui-settings-panel-armor_defaults = Збережені типові параметри

## ui.settings.licenses
ui-settings-licenses-title = Про програму та ліцензії
ui-settings-licenses-back = Назад до налаштувань
ui-settings-licenses-third_party_intro = Ця програма містить наведені нижче сторонні компоненти. Виберіть запис, щоб показати пакети, які його використовують, і повний текст ліцензії.

## ui.settings.armor
ui-settings-armor-no_defaults = (немає збережених параметрів)
ui-settings-armor-xray_highlight_description = Коли підсвічування наведеної частини видно крізь те, що розташоване перед нею
ui-settings-armor-display_defaults = Типове відображення
ui-settings-armor-display_defaults_description = З чим відкривається нова панель перегляду моделей. Зміни в перегляді моделей зберігаються тут.
ui-settings-armor-opacity_defaults = Типова прозорість
ui-settings-armor-opacity_defaults_description = Прозорість броні та ватерлінії, з якою відкривається нова панель перегляду моделей
ui-settings-armor-lighting_defaults_description = Чи підсвічується корпус у новій панелі перегляду моделей і з якого пресета починається освітлення
ui-settings-armor-hull_all_visible = Показувати весь корпус
ui-settings-armor-armor_all_visible = Показувати всю броню
ui-settings-armor-waterline_opacity = Прозорість ватерлінії

## ui.app
ui-app-status_cache_checking = Перевірка кешу ігрових даних
ui-app-status_cache_validating = Перевірка цілісності кешу ігрових даних
ui-app-status_cache_downloading = Завантаження ігрових даних
ui-app-status_cache_planning = Запит переліку опублікованих ігрових даних
ui-app-drop_to_load = Відпустіть, щоб завантажити { $file }
ui-app-drop_to_list = Відпустіть, щоб показати повтори з { $folder }
ui-app-drop_to_list_replays = Відпустіть, щоб показати { $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
}
ui-app-drop_to_list_folders = Відпустіть, щоб показати реплеї з { $count ->
    [one] { $count } теки
    [few] { $count } тек
    [many] { $count } тек
   *[other] { $count } тек
}
ui-app-drop_to_open_and_list = Відпустіть, щоб відкрити { $file } і показати реплеї з { $folders }
ui-app-drop_to_list_replays_and_folders = Відпустіть, щоб показати { $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
} і реплеї з { $folders }
ui-app-drop_folder_count = { $count ->
    [one] { $count } тека
    [few] { $count } теки
    [many] { $count } тек
   *[other] { $count } тек
}
ui-app-reading_replay = Читання { $replay }
ui-app-reading_replays = Читання { $count ->
    [one] { $count } реплею
    [few] { $count } реплеїв
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
}
ui-app-status_constants_generating = Оновлення ігрових констант для { $version }
ui-app-worker_constants = Обробник ігрових констант
ui-app-worker_live_match = Стеження за боєм
ui-app-worker_replay_loader = Завантажувач реплеїв
ui-app-worker_restarting = { $worker }: зупинено, перезапуск
ui-app-worker_stalled = { $worker }: не відповідає
ui-app-worker_stopped = { $worker }: зупинено
ui-app-status_indexing = Індексування реплеїв
ui-app-status_of = { $done } з { $total }
ui-app-status_tasks = { $count ->
    [one] Виконується { $count } завдання
    [few] Виконуються { $count } завдання
    [many] Виконується { $count } завдань
   *[other] Виконується { $count } завдань
}
ui-app-status_show_panel = Показати панель: { $panel }
ui-app-status_hide_panel = Сховати панель: { $panel }
ui-app-panel_left = Ліва
ui-app-panel_right = Права
ui-app-panel_bottom = Нижня
ui-app-debug_build = Налагоджувальна збірка

## ui.palette
ui-palette-title = Команди
ui-palette-placeholder = Введіть команду або пошуковий запит...
ui-palette-go_to = Перейти: { $tab }
ui-palette-advanced_search = Розширений пошук...
ui-palette-set_theme = Тема: { $theme }
ui-palette-games_i_died_in = Бої, у яких мене знищили
ui-palette-games_i_won = Бої, які я виграв
ui-palette-send_all_replays = Надіслати всі реплеї на ShipBuilds
ui-palette-send_all_replays_again = Надіслати всі реплеї на ShipBuilds (ігнорувати журнал)
ui-palette-generate_stats_card = Створити картку статистики з вибраних реплеїв
ui-palette-search_players = Пошук гравців...
ui-palette-my_matches_in_ship = Мої бої на кораблі...
ui-palette-open_ship_in_armor_viewer = Відкрити корабель у перегляді моделей...
ui-palette-open_ship_in_shiptool = Відкрити корабель у ShipTool...
ui-palette-players_title = Пошук гравців
ui-palette-my_ships_title = Мої бої на кораблі
ui-palette-armor_ships_title = Відкрити корабель у перегляді моделей
ui-palette-shiptool_ships_title = Відкрити корабель у ShipTool
ui-palette-players_placeholder = Пошук гравців за ім'ям...
ui-palette-my_ships_placeholder = Пошук кораблів, на яких ви грали...
ui-palette-armor_ships_placeholder = Пошук будь-якого корабля за назвою...
ui-palette-armor_ship_row = { $name } -- рівень { $tier }, { $class }, { $nation }
ui-palette-back_hint = Esc: назад
ui-palette-ships_loading = Завантаження списку кораблів...
ui-palette-ships_unavailable = Немає списку кораблів: { $reason }
ui-palette-matches_found = { $count ->
    [one] { $count } збіг
    [few] { $count } збіги
    [many] { $count } збігів
   *[other] { $count } збігів
}
ui-palette-sample_stats = Налагодження: показати зразкові дані у статистиці
ui-palette-restore_stats = Налагодження: показати записані дані у статистиці

## ui.replay.hover
ui-replay-hover-ship = Корабель
ui-replay-hover-map = Карта
ui-replay-hover-mode = Режим
ui-replay-hover-blank_mode = Порожньо
ui-replay-hover-played = Зіграно
ui-replay-hover-stats = Статистика
ui-replay-hover-damage = Шкода
ui-replay-hover-kills = Знищено
ui-replay-hover-result = Результат
ui-replay-hover-division = Дивізіон
ui-replay-hover-twitch = Чат Twitch
ui-replay-hover-gross_credits = Зароблено кредитів
ui-replay-hover-battle_cost = Вартість бою
ui-replay-hover-net_credits = Чистий прибуток

## ui.replay.renderer
ui-replay-renderer-export_video = Рендер у відео
ui-replay-renderer-export_clipboard = Рендер у буфер обміну
ui-replay-renderer-export_saved = Відео збережено до { $path }
ui-replay-renderer-export_copied = Відео скопійовано до буфера обміну
ui-replay-renderer-export_not_written = Не вдалося відрендерити відео: { $reason }
ui-replay-renderer-pop_out = Відкрити в окремому вікні
ui-replay-renderer-export_path_unusable = У це розташування неможливо записати
ui-replay-renderer-batch_started = Рендер { $count ->
    [one] { $count } реплею
    [few] { $count } реплеїв
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
} до { $dir }
ui-replay-renderer-batch_finished = Відрендерено { $written ->
    [one] { $written } реплей
    [few] { $written } реплеї
    [many] { $written } реплеїв
   *[other] { $written } реплеїв
}; не вдалося відрендерити: { $failed }
ui-replay-renderer-batch_all_written = Відрендерено { $written ->
    [one] { $written } реплей
    [few] { $written } реплеї
    [many] { $written } реплеїв
   *[other] { $written } реплеїв
}
ui-replay-renderer-batch_copied = { $written ->
    [one] Відрендерено { $written } реплей і поміщено його до буфера обміну
    [few] Відрендерено { $written } реплеї і поміщено їх до буфера обміну
    [many] Відрендерено { $written } реплеїв і поміщено їх до буфера обміну
   *[other] Відрендерено { $written } реплеїв і поміщено їх до буфера обміну
}
ui-replay-renderer-batch_clipboard_failed = Не вдалося скопіювати готові відео до буфера обміну: { $reason }
ui-replay-renderer-draw_failed = Не вдалося відобразити бій: { $reason }
ui-replay-renderer-batch_progress = Рендер { $done } з { $total }: { $replay }
ui-replay-renderer-batch_stopped = Рендеринг у { $dir } зупинено через внутрішню помилку: { $reason }
ui-replay-renderer-baking = Читання реплею та обробка бою...
ui-replay-renderer-failed = Не вдалося відтворити цей реплей
ui-replay-renderer-play = Відтворити
ui-replay-renderer-pause = Пауза

## ui.renderer.annotations
ui-renderer-annotations-title = Інструменти малювання
ui-renderer-annotations-pin = Закріпити інструменти малювання
ui-renderer-annotations-unpin = Відкріпити інструменти малювання
ui-renderer-annotations-undo = Скасувати
ui-renderer-annotations-redo = Повернути
ui-renderer-annotations-ship_hint = Знайти корабель
ui-renderer-annotations-no_ship = Корабель не вибрано
ui-renderer-annotations-nib = Товщина лінії
ui-renderer-annotations-thinner = Тонша лінія
ui-renderer-annotations-thicker = Товща лінія
ui-renderer-annotations-shortcuts_title = Сполучення клавіш
ui-renderer-annotations-shortcuts_tools = Інструменти
ui-renderer-annotations-shortcuts_actions = Дії
ui-renderer-annotations-tool_select = Вибір
ui-renderer-annotations-tool_arrow = Стрілка
ui-renderer-annotations-tool_freehand = Довільна лінія
ui-renderer-annotations-tool_line = Лінія
ui-renderer-annotations-tool_circle = Коло
ui-renderer-annotations-tool_rectangle = Прямокутник
ui-renderer-annotations-tool_triangle = Трикутник
ui-renderer-annotations-tool_measurement = Вимірювання
ui-renderer-annotations-tool_text = Текст
ui-renderer-annotations-tool_eraser = Гумка
ui-renderer-annotations-action_undo = Скасувати
ui-renderer-annotations-action_multi_select = Множинний вибір
ui-renderer-annotations-action_stroke_width = Товщина лінії
ui-renderer-annotations-action_delete = Видалити
ui-renderer-annotations-action_cancel = Скасувати / зняти вибір
ui-renderer-annotations-toggle_fill = Натисніть ще раз, щоб перемкнути заливку
ui-renderer-annotations-clear_all = Очистити все
ui-renderer-annotations-edit = Змінити малюнок
ui-renderer-annotations-size = Розмір
ui-renderer-annotations-color = Колір
ui-renderer-annotations-custom_ink = Власний колір
ui-renderer-annotations-filled = Заливка
ui-renderer-annotations-locked = Анотації заблоковано хостом
ui-renderer-annotations-text = Напис
ui-renderer-annotations-text_hint = Введіть текст і натисніть Enter
ui-renderer-annotations-text_size = Розмір тексту
ui-renderer-annotations-smaller_text = Менший текст
ui-renderer-annotations-larger_text = Більший текст

## ui.armor.cast
ui-armor-cast-prompt = { $key }+клацання по корпусу додає точку влучання
ui-armor-cast-empty = Точок влучання поки немає
ui-armor-cast-miss_nothing_under_pointer = Під курсором немає броньової плити
ui-armor-cast-miss_thickness_unknown = Плити цієї моделі не мають відомої товщини, по якій можна вистрілити
ui-armor-cast-miss_no_plate_on_path = Траєкторія снаряда під цим кутом не перетинає жодної броньової плити

## ui.armor.pen
ui-armor-pen-search_hint = Пошук кораблів для порівняння...
ui-armor-pen-add_a_ship = Знайдіть і додайте кораблі вище, щоб порівняти пробиття
ui-armor-pen-hover_a_plate = Наведіть на плиту корабля, щоб перевірити її
ui-armor-pen-awaiting_plate = наведіть на плиту
ui-armor-pen-clear_all = Очистити все
ui-armor-pen-remove = Прибрати з порівняння
ui-armor-pen-firing_ship_tooltip = Використовувати снаряди цього корабля для траєкторій
ui-armor-pen-use_for_trajectory = Для траєкторії
ui-armor-pen-no_shells = { $ship } не має снарядів головного калібру
ui-armor-pen-ifhe = IFHE
ui-armor-pen-ifhe_tooltip = Інерційний детонатор ОФ-снарядів збільшує пробиття ОФ-снарядів на чверть
ui-armor-pen-ifhe_applied = IFHE застосовано: пробиття HE +25%
ui-armor-pen-penetrates = пробиває
ui-armor-pen-overmatches = пробиває за калібром
ui-armor-pen-shatters = не пробиває
ui-armor-pen-angle_dependent = залежить від кута
ui-armor-pen-no_data = немає даних про пробиття

## ui.armor.splash
ui-armor-splash-hint = Натисніть на броню в режимі сплешу, щоб побачити, яких зон досягає розрив
ui-armor-splash-half_extent = Половина розміру розриву: { $value } од. моделі
ui-armor-splash-triangles = Трикутників броні в зоні розриву: { $total }, пробито: { $penetrated }
ui-armor-splash-no_zones = У цій точці не перетинається жодна зона сплешу
ui-armor-splash-zones = Зони в області розриву
ui-armor-splash-direct_hit = Пряме влучання
ui-armor-splash-hp = { $value } HP
ui-armor-splash-section = Зони сплешу

## ui.armor.export
ui-armor-export-hull = Корпус
ui-armor-export-contents = Вміст
ui-armor-export-contents_mesh = Модель
ui-armor-export-contents_armor = Броня
ui-armor-export-contents_both = Модель і броня
ui-armor-export-lod = Деталізація моделі
ui-armor-export-lod_tooltip = 0 - найвища деталізація. Броня не має рівнів деталізації й не змінюється.
ui-armor-export-res = Роздільність текстур
ui-armor-export-res_full = Повна
ui-armor-export-res_2048 = 2048 px
ui-armor-export-res_1024 = 1024 px
ui-armor-export-res_512 = 512 px
ui-armor-export-camos = Камуфляжі
ui-armor-export-camo_select_none = Зняти вибір
ui-armor-export-camo_reset = Скинути до типових
ui-armor-export-loading_details = Завантаження...
ui-armor-export-size_estimate = Орієнтовний розмір файлу: { $size }
ui-armor-export-size_breakdown = Геометрія { $geometry } (точно), текстури { $textures } (орієнтовно)
ui-armor-export-size_incomplete = Не вдалося оцінити { $count ->
    [one] { $count } камуфляж
    [few] { $count } камуфляжі
    [many] { $count } камуфляжів
   *[other] { $count } камуфляжів
}; розмір може бути неповним
ui-armor-export-exporting = Експорт { $ship }...
ui-armor-export-already_running = Експорт уже виконується
ui-armor-export-exported = Експортовано { $ship }
ui-armor-export-exported_with_size = Експортовано { $ship } ({ $size })
ui-armor-export-vehicle_not_found = Корабель не знайдено
ui-armor-export-export_failed = Помилка експорту: { $error }

## ui.armor.outcome
ui-armor-outcome-penetration = Пробиття
ui-armor-outcome-citadel = Цитадель
ui-armor-outcome-ricochet = Рикошет
ui-armor-outcome-shatter = Непробиття
ui-armor-outcome-overpenetration = Наскрізне пробиття
ui-armor-outcome-underwater = Під водою
ui-armor-outcome-unknown = Нерозпізнано ({ $raw })
ui-armor-outcome-stopped = Застряг у броні

## ui.tactics
ui-tactics-a_peers_board = Дошка, якою поділився інший учасник сесії
ui-tactics-map = Карта
ui-tactics-map_hint = Знайти карту
ui-tactics-mode = Режим
ui-tactics-pick_a_map = Оберіть карту для малювання
ui-tactics-drawing = Малювання карти...
ui-tactics-reset_view = Скинути вигляд
ui-tactics-add_cap = Додати точку
ui-tactics-add_cap_tooltip = Розмістити точку захоплення наступним клацанням по карті
ui-tactics-selected_cap = Точка { $letter }
ui-tactics-cap_radius = { $km } км
ui-tactics-cap_team = Команда
ui-tactics-cap_team_tooltip = Змінити команду вибраної точки захоплення
ui-tactics-cap_letter = Літера
ui-tactics-cap_letter_tooltip = Змінити літеру вибраної точки захоплення
ui-tactics-team_neutral = Нейтральна
ui-tactics-team_one = Команда 1 (зелена)
ui-tactics-team_two = Команда 2 (червона)
ui-tactics-delete_cap = Видалити
ui-tactics-delete_cap_tooltip = Видалити вибрану точку захоплення
ui-tactics-cap_replay_delete_tooltip = Точку захоплення, завантажену з реплею, неможливо видалити
ui-tactics-cap_narrow_tooltip = Зменшити радіус вибраної точки захоплення
ui-tactics-cap_widen_tooltip = Збільшити радіус вибраної точки захоплення
ui-tactics-undo_tooltip = Скасувати останню зміну дошки ({ $shortcut })
ui-tactics-redo_tooltip = Повернути останню скасовану зміну дошки ({ $shortcut } або { $alternate })
ui-tactics-clear_caps = Очистити додані точки
ui-tactics-clear_added_caps_tooltip = Видалити точки захоплення, додані користувачем
ui-tactics-preset_name = Назва дошки
ui-tactics-preset_save = Зберегти
ui-tactics-preset_delete = Видалити
ui-tactics-reset_board = Скинути дошку
ui-tactics-reset_board_tooltip = Відновити точки з вибраного режиму та очистити малюнки
ui-tactics-preset_needs_a_name = Спочатку дайте дошці назву
ui-tactics-preset_needs_a_map = Спочатку оберіть для дошки карту
ui-tactics-preset_saved = Збережено { $name }
ui-tactics-preset_save_failed = Не вдалося зберегти дошку: { $error }
ui-tactics-preset_load_failed = Не вдалося відкрити дошку: { $error }
ui-tactics-preset_delete_failed = Не вдалося видалити дошку: { $error }
ui-tactics-presets = Збережені дошки
ui-tactics-preset_open = Відкрити
ui-tactics-clear_drawing = Очистити малюнок
ui-tactics-scan_replays = Заповнити точки з реплеїв
ui-tactics-scan_replays_tooltip = Прочитати з реплеїв розташування точок захоплення для режимів, у яких їх зіграно
ui-tactics-scan_needs_game_data = Спочатку завантажте версію гри
ui-tactics-scan_failed = Читання реплеїв зупинено через внутрішню помилку: { $error }
ui-tactics-scan_running = Читання реплеїв...
ui-tactics-scan_progress = Читання реплеїв... { $read } / { $total }
ui-tactics-scan_done = Прочитано { $total ->
    [one] { $total } реплей
    [few] { $total } реплеї
    [many] { $total } реплеїв
   *[other] { $total } реплеїв
} і знайдено { $added ->
    [one] { $added } нове розташування
    [few] { $added } нові розташування
    [many] { $added } нових розташувань
   *[other] { $added } нових розташувань
}
ui-tactics-session_boards_full = У сесії вже відкрито { $limit ->
    [one] { $limit } дошку
    [few] { $limit } дошки
    [many] { $limit } дошок
   *[other] { $limit } дошок
}, тому ця дошка залишається на своїй мапі
ui-tactics-board_not_shared = У сесії вже відкрито { $limit ->
    [one] { $limit } дошку
    [few] { $limit } дошки
    [many] { $limit } дошок
   *[other] { $limit } дошок
}, тому ця дошка не буде спільною, доки одна з них не закриється
ui-tactics-action_straight_arrow = Пряма стрілка
ui-tactics-action_turn_ship = Повернути корабель, що розміщується
ui-tactics-action_ping = Позначити точку на мапі
ui-tactics-peer_board_closed = Учасник закрив спільну тактичну дошку
ui-tactics-placing = Розміщення { $ship }
ui-tactics-side_friendly = Союзник
ui-tactics-side_enemy = Противник
ui-tactics-ink_white = Білий колір
ui-tactics-ink_gray = Сірий колір
ui-tactics-ink_red = Червоний колір
ui-tactics-ink_orange = Помаранчевий колір
ui-tactics-ink_yellow = Жовтий колір
ui-tactics-ink_green = Зелений колір
ui-tactics-ink_blue = Синій колір
ui-tactics-ink_purple = Фіолетовий колір
ui-tactics-ink_pink = Рожевий колір
ui-tactics-no_map_art = Ця версія не містить зображення для цієї карти
ui-tactics-ship_config = Налаштування корабля
ui-tactics-hull = Корпус
ui-tactics-hull_default = Типово
ui-tactics-modifiers = Модифікатори
ui-tactics-concealment_expert = Майстер маскування
ui-tactics-gun_range_mod = Мод. дальності ГК
ui-tactics-secondary_range_mod = Мод. дальності ДК
ui-tactics-ship_ranges = Кола дальності
ui-tactics-shape = Фігура
ui-tactics-shape_size = Розмір
ui-tactics-shape_size_km = Розмір (км)
ui-tactics-shape_filled = Заливка
ui-tactics-shape_smaller = Зменшити фігуру
ui-tactics-shape_larger = Збільшити фігуру

## ui.armor.sim
ui-armor-sim-overmatch_rules_out_ricochet = Оверматч, тому рикошету немає
ui-armor-sim-always_ricochet_band = Рикошет: кут у діапазоні гарантованого рикошету
ui-armor-sim-ricochet_angle_too_low = Рикошет неможливий, кут замалий

## ui.launcher
ui-launcher-rescan = Пересканувати
ui-launcher-add_install = Додати встановлення...
ui-launcher-add_install_title = Каталог встановлення World of Warships
ui-launcher-no_installs = Встановлень не знайдено. Додайте наявне або встановіть гру нижче.
ui-launcher-managed_by_steam = керується Steam
ui-launcher-checking_updates = перевірка оновлень
ui-launcher-up_to_date = Актуальна версія
ui-launcher-update_available = Доступне оновлення: { $parts }
ui-launcher-not_installed = не встановлено: { $parts }
ui-launcher-check_failed = помилка перевірки оновлень: { $error }
ui-launcher-recheck = Перевірити знову
ui-launcher-download = Завантажити / оновити...
ui-launcher-download_title = Куди встановити версію
ui-launcher-download_hint = Нове встановлення займає десятки ГБ; дельта-оновлення ще не підтримуються, тому змінена частина завантажується повністю.
ui-launcher-pause = Пауза
ui-launcher-cancel = Скасувати
ui-launcher-resume = Продовжити
ui-launcher-paused = Завантаження призупинено; підготовлені файли збережено.
ui-launcher-installed = Встановлено
ui-launcher-installed_skipped = Встановлено (пропущено { $count ->
    [one] { $count } дельта-частину
    [few] { $count } дельта-частини
    [many] { $count } дельта-частин
   *[other] { $count } дельта-частин
}: ще не підтримуються, завантажено, але не застосовано)
ui-launcher-download_failed = Помилка завантаження: { $error }
ui-launcher-update_in_place = Оновлення встановлюється в теку самої інсталяції. Виберіть { $path }, щоб оновити її.
ui-launcher-cancelled = Завантаження скасовано.
ui-launcher-launch_failed = Помилка запуску: { $error }
ui-launcher-use_for_toolkit = Використовувати в Toolkit
ui-launcher-install_heading = Встановити гру
ui-launcher-install_hint = Нове встановлення займає десятки ГБ.
ui-launcher-install_title = Куди встановити гру
ui-launcher-install = Встановити...
ui-launcher-checking_version = перевірка доступної версії
ui-launcher-version = версія { $version }
ui-launcher-version_unreported = версію клієнта не повідомлено
ui-launcher-unavailable = недоступно: { $error }
ui-launcher-retry = Повторити

## ui.launcher.account
ui-launcher-account-sign_in = Увійти
ui-launcher-account-add_title = Додати обліковий запис
ui-launcher-account-again_title = Увійти знову
ui-launcher-account-memory_only = Вхід виконано лише для цього сеансу. Його не збережено, тому після перезапуску потрібно буде увійти знову.
ui-launcher-account-password_note = Ваш пароль передається лише Wargaming і ніколи не зберігається.
ui-launcher-account-realm_fixed = Регіон: { $realm }
ui-launcher-account-email = Ел. пошта
ui-launcher-account-password = Пароль
ui-launcher-account-code = Код двофакторної автентифікації
ui-launcher-account-code_required = Потрібен код двофакторної автентифікації.
ui-launcher-account-use_backup_code = Використати резервний код
ui-launcher-account-submit_code = Надіслати код
ui-launcher-account-captcha = Для цього входу потрібна CAPTCHA, яку цей лаунчер поки не може показати. Увійдіть один раз через офіційний Wargaming Game Center або wargaming.net у браузері, а потім спробуйте знову.

## ui.launcher.sign_in_error
ui-launcher-sign_in_error-wrong_credentials = Неправильна адреса електронної пошти або пароль.
ui-launcher-sign_in_error-two_factor_required = Для цього облікового запису потрібне двофакторне підтвердження. Підтвердьте вхід у Wargaming Auth або кодом з листа, а потім увійдіть знову.
ui-launcher-sign_in_error-two_factor_invalid = Двофакторний код неправильний або застарів. Введіть новий код.
ui-launcher-sign_in_error-captcha_required = Wargaming вимагає CAPTCHA. Увійдіть один раз в офіційному Game Center або на wargaming.net, а потім спробуйте знову.
ui-launcher-sign_in_error-rate_limited = Забагато спроб входу. Зачекайте кілька хвилин і спробуйте знову.
ui-launcher-sign_in_error-account_banned = Цей обліковий запис заблоковано.
ui-launcher-sign_in_error-network_unreachable = Не вдається з'єднатися з Wargaming. Перевірте підключення до інтернету.
ui-launcher-sign_in_error-service_unavailable = Служба входу Wargaming недоступна. Спробуйте пізніше.
ui-launcher-sign_in_error-session_expired = Термін дії збереженого входу минув. Увійдіть знову.
ui-launcher-sign_in_error-keyring_locked = Системне сховище ключів заблоковано. Розблокуйте його, а потім увійдіть знову.
ui-launcher-sign_in_error-not_saved = Вхід виконано, але зберегти його не вдалося. Після перезапуску потрібно буде увійти знову.
ui-launcher-sign_in_error-unexpected = Не вдалося увійти. Подробиці в журналі.

## ui.launcher.realm
ui-launcher-realm-eu = Європа
ui-launcher-realm-na = Північна Америка
ui-launcher-realm-asia = Азія

## ui.launcher.runner
ui-launcher-runner-looking = Пошук Proton.
ui-launcher-runner-steam_proton = { $name } зі Steam
ui-launcher-runner-umu = umu-run з { $name }
ui-launcher-runner-umu_default = umu-run з UMU-Proton
ui-launcher-runner-native = Гра запускається нативно.
ui-launcher-runner-first_run_prefix = Під час першого запуску створюється префікс Wine, це займає кілька секунд.
ui-launcher-runner-first_run_download = Під час першого запуску завантажуються UMU-Proton і середовище виконання Steam, близько 700 МБ.
ui-launcher-runner-choose = Вибрати теку Proton
ui-launcher-runner-automatic = Знайти автоматично
ui-launcher-runner-detect = Шукати знову
ui-launcher-runner-needed = Для запуску в Linux потрібен Proton. Установіть Steam із Proton або umu-launcher.

## ui.replay.damage_share
ui-replay-damage_share-mode = Шкода як частка від загальної в іншого корабля
ui-replay-damage_share-dealt = { $pct } шкоди, завданої { $ship }, припало на { $other }.
ui-replay-damage_share-dealt_inverse = { $pct } шкоди, отриманої { $other }, завдав { $ship }.
ui-replay-damage_share-received = { $pct } шкоди, отриманої { $ship }, завдав { $other }.
ui-replay-damage_share-received_inverse = { $pct } шкоди, завданої { $other }, припало на { $ship }.
ui-replay-damage_share-hold = Утримуйте { $key } для інверсії.
ui-replay-damage_share-release = Відпустіть { $key }, щоб повернутися.

## ui.reindex
ui-reindex-context = { $count ->
    [1] Примусово переіндексувати
    [one] Примусово переіндексувати { $count } реплей
    [few] Примусово переіндексувати { $count } реплеї
    [many] Примусово переіндексувати { $count } реплеїв
   *[other] Примусово переіндексувати { $count } реплеїв
}
ui-reindex-palette_by_version = Примусова переіндексація реплеїв: за версією
ui-reindex-palette_all = Примусова переіндексація реплеїв: усі
ui-reindex-versions_title = Примусова переіндексація реплеїв: за версією
ui-reindex-versions_placeholder = Фільтр версій гри...
ui-reindex-version_row = { $version } -- { $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
}
ui-reindex-no_versions = У жодному реплеї зі списку не вказано версію гри
ui-reindex-confirm_title = Примусова переіндексація реплеїв
ui-reindex-confirm_ok = Переіндексувати
ui-reindex-confirm_count = { $count ->
    [one] { $count } реплей буде прочитано знову, а його запис в індексі перезаписано.
    [few] { $count } реплеї буде прочитано знову, а їхні записи в індексі перезаписано.
    [many] { $count } реплеїв буде прочитано знову, а їхні записи в індексі перезаписано.
   *[other] { $count } реплеїв буде прочитано знову, а їхні записи в індексі перезаписано.
}
ui-reindex-confirm_range = Зіграно з { $oldest } по { $newest }.
ui-reindex-confirm_undated = { $count ->
    [one] { $count } реплей для читання не має читабельної дати бою і не входить до цього діапазону.
    [few] { $count } реплеї для читання не мають читабельної дати бою і не входять до цього діапазону.
    [many] { $count } реплеїв для читання не мають читабельної дати бою і не входять до цього діапазону.
   *[other] { $count } реплеїв для читання не мають читабельної дати бою і не входять до цього діапазону.
}
ui-reindex-confirm_downloads = Спочатку буде завантажено ігрові дані для цих версій:
ui-reindex-confirm_unobtainable = Для цих версій неможливо отримати ігрові дані, тому { $count ->
    [one] { $count } їхній реплей пропускається:
    [few] { $count } їхні реплеї пропускаються:
    [many] { $count } їхніх реплеїв пропускаються:
   *[other] { $count } їхніх реплеїв пропускаються:
}
ui-reindex-confirm_no_cache_dir = Не задано теку кешу ігрових даних, тому ігрові дані для цих версій неможливо завантажити, і { $count ->
    [one] { $count } їхній реплей пропускається:
    [few] { $count } їхні реплеї пропускаються:
    [many] { $count } їхніх реплеїв пропускаються:
   *[other] { $count } їхніх реплеїв пропускаються:
}
ui-reindex-confirm_no_build = { $count ->
    [one] У { $count } реплеї не вказано збірку гри, його пропущено.
    [few] У { $count } реплеях не вказано збірку гри, їх пропущено.
    [many] У { $count } реплеях не вказано збірку гри, їх пропущено.
   *[other] У { $count } реплеях не вказано збірку гри, їх пропущено.
}
ui-reindex-confirm_no_version = { $count ->
    [one] У { $count } реплеї не вказано читабельну версію гри, його пропущено.
    [few] У { $count } реплеях не вказано читабельну версію гри, їх пропущено.
    [many] У { $count } реплеях не вказано читабельну версію гри, їх пропущено.
   *[other] У { $count } реплеях не вказано читабельну версію гри, їх пропущено.
}
ui-reindex-build_row = { $version } (збірка { $build }): { $count ->
    [one] { $count } реплей
    [few] { $count } реплеї
    [many] { $count } реплеїв
   *[other] { $count } реплеїв
}
ui-reindex-nothing_listed = У списку немає реплеїв для переіндексації.
ui-reindex-nothing_readable = Жоден із цих реплеїв не можна переіндексувати: для них немає ігрових даних (пропущено: { $count }).
ui-reindex-no_game_data = Реплеї неможливо прочитати, доки не вказано теку гри.
ui-reindex-busy_index = Індексація вже виконується.
ui-reindex-busy_cache = Завдання ігрових даних уже виконується. Спробуйте ще раз після його завершення.
ui-reindex-planning = Перевірка доступних ігрових даних...
ui-reindex-no_index = Індекс реплеїв не відкрито, тому нічого не переіндексовано.
ui-reindex-done = Переіндексовано { $indexed ->
    [one] { $indexed } реплей
    [few] { $indexed } реплеї
    [many] { $indexed } реплеїв
   *[other] { $indexed } реплеїв
}; пропущено: { $skipped }, не вдалося прочитати: { $failed }
ui-reindex-stopped = Переіндексацію зупинено: переіндексовано { $indexed }, пропущено { $skipped }, не вдалося прочитати { $failed }
ui-reindex-stopped_before_reading = Переіндексацію зупинено до читання будь-якого реплею.

## ui.index_folder
ui-index_folder-tooltip = Проіндексувати всі реплеї з цього списку, яких ще немає в індексі реплеїв
ui-index_folder-confirm_title = Індексація реплеїв
ui-index_folder-confirm_ok = Індексувати
ui-index_folder-confirm_count = { $count ->
    [one] { $count } реплей із цього списку ще немає в індексі реплеїв, його буде прочитано й додано до нього.
    [few] { $count } реплеї з цього списку ще немає в індексі реплеїв, їх буде прочитано й додано до нього.
    [many] { $count } реплеїв з цього списку ще немає в індексі реплеїв, їх буде прочитано й додано до нього.
   *[other] { $count } реплеїв з цього списку ще немає в індексі реплеїв, їх буде прочитано й додано до нього.
}
ui-index_folder-note_live = Проіндексовані реплеї додаються до індексу реплеїв, який використовують Пошук і Відстеження гравців.
ui-index_folder-note_folder = Проіндексовані реплеї додаються до індексу реплеїв під власним джерелом цього каталогу ({ $dir }). Пошук і список гравців у Відстеженні гравців їх враховують. Список кланів у Відстеженні гравців читає лише реплеї самої гри.
ui-index_folder-nothing_listed = У цьому списку немає реплеїв для індексації.
ui-index_folder-nothing_missing = Усі реплеї в цьому списку вже проіндексовано.
ui-index_folder-unreadable_index = Не вдалося прочитати індекс реплеїв.
ui-index_folder-done = Проіндексовано { $indexed ->
    [one] { $indexed } реплей
    [few] { $indexed } реплеї
    [many] { $indexed } реплеїв
   *[other] { $indexed } реплеїв
}; пропущено: { $skipped }, не вдалося прочитати: { $failed }
ui-index_folder-stopped = Індексацію зупинено: проіндексовано { $indexed }, пропущено { $skipped }, не вдалося прочитати { $failed }
ui-index_folder-stopped_before_reading = Індексацію зупинено до читання будь-якого реплею.

## ui.replay_folders
ui-replay_folders-install = Гра
ui-replay_folders-watched = Відстежується: нові та змінені реплеї з'являються тут
ui-replay_folders-unwatched = Не відстежується: скористайтеся «Оновити», щоб перечитати
ui-replay_folders-unseen = { $count ->
    [one] { $count } новий або змінений реплей з останнього перегляду
    [few] { $count } нові або змінені реплеї з останнього перегляду
    [many] { $count } нових або змінених реплеїв з останнього перегляду
   *[other] { $count } нових або змінених реплеїв з останнього перегляду
}
ui-replay_folders-missing = Цей каталог більше не існує: { $dir }
ui-replay_folders-missing_hint = Він відкриватиметься тут під час кожного запуску, доки ви його не відкріпите.
ui-replay_folders-pin = Закріпити
ui-replay_folders-unpin = Відкріпити
ui-replay_folders-refresh = Оновити
ui-replay_folders-close = Закрити
ui-replay_folders-pins_unreadable = Не вдалося прочитати закріплені каталоги реплеїв.
ui-replay_folders-game_data_available = Для перелічених реплеїв доступні ігрові дані.
ui-replay_folders-browse = Огляд...
ui-replay_folders-recent_title = Відкрити каталог реплеїв
ui-replay_folders-recent_placeholder = Фільтр нещодавніх каталогів...
ui-replay_folders-recent_missing = Цей каталог більше не існує і його вилучено зі списку нещодавніх: { $dir }
ui-replay_folders-checking = Пошук { $dir }...
ui-replay_folders-indexing = Індексація { $dir }
ui-replay_folders-indexing_in_background = Цей каталог ще індексується
ui-replay_folders-search_while_indexing = Цей каталог ще індексується, тому результати поки неповні. Повторіть пошук після завершення.
ui-replay_folders-source_failed = Не вдається проіндексувати реплеї цього каталогу: { $error }
ui-replay_folders-restart_watch = Перезапустити відстеження
ui-replay_folders-watch_stopped = Відстеження { $folder } зупинено: { $cause }.
ui-replay_folders-watch_restarting = Перезапуск через { $seconds } с (спроба { $attempt } з { $attempts }).
ui-replay_folders-watch_gave_up = Перезапуск не вдався { $attempts ->
    [one] { $attempts } раз
    [few] { $attempts } рази
    [many] { $attempts } разів
   *[other] { $attempts } разів
}, нові спроби не виконуються.
ui-replay_folders-watch_restart_hint = Натисніть червону крапку або виберіть «Перезапустити відстеження» в меню вкладки, щоб перезапустити його зараз.
ui-replay_folders-watch_resumed = Відстеження { $folder } відновлено.
ui-replay_folders-watch_cause_backend = файлова система повідомила про помилку: { $error }
ui-replay_folders-watch_cause_gone = папку було переміщено або видалено
ui-replay_folders-watch_cause_panicked = внутрішня помилка: { $error }
ui-replay_folders-watch_cause_exited = відстеження неочікувано завершилося
ui-replay_folders-dropped = Перетягнуті
ui-replay_folders-dropped_numbered = Перетягнуті { $number }
ui-replay_folders-dropped_count = { $count ->
    [one] { $count } перетягнутий реплей
    [few] { $count } перетягнуті реплеї
    [many] { $count } перетягнутих реплеїв
   *[other] { $count } перетягнутих реплеїв
}
ui-replay_folders-dropped_no_source = Перетягнуті реплеї індексуються разом із власними каталогами. Відкрийте каталог, щоб шукати в ньому або проіндексувати його.
ui-replay_folders-unreadable_replay = Не вдалося прочитати: { $error }

## ui.models
ui-models-heading = Моделі
ui-models-loading = Завантаження моделей...
ui-models-unavailable = Моделі недоступні
ui-models-search = Пошук кораблів і моделей...
ui-models-open = Відкрити
ui-models-export = Експортувати модель
ui-models-copy_path = Копіювати шлях до моделі
ui-models-path_copied = Скопійовано: { $path }
ui-models-skin_replaces = Замінює { $model }, коли встановлено { $exterior }
ui-models-geometry_absent = Немає у файлах гри
ui-models-geometry_none = Ця модель не має геометрії
ui-models-hardpoints_tooltip = Показати точки кріплення
ui-models-common = Спільні моделі

## ui.models.group
ui-models-group-gameplay = Ігрові
ui-models-group-building = Будівлі
ui-models-group-character = Персонажі
ui-models-group-location = Локації
ui-models-group-port = Порти
ui-models-group-style = Стилі
ui-models-group-other = Інші моделі

## ui.models.building
ui-models-building-weapon = Озброєння будівель
ui-models-building-unassigned = Непризначені будівлі
ui-models-building-unspecified = Будівлі без типу

## ui.models.misc
ui-models-misc-crane = Крани
ui-models-misc-anchor = Якорі
ui-models-misc-deck_fitting = Палубне обладнання
ui-models-misc-instrument = Прилади
ui-models-misc-propeller = Гребні гвинти
ui-models-misc-searchlight = Прожектори
ui-models-misc-boat = Шлюпки
ui-models-misc-flag = Прапори
ui-models-misc-insignia = Знаки розрізнення
ui-models-misc-railing = Леєри
ui-models-misc-hatch = Люки
ui-models-misc-ventilation = Вентиляція
ui-models-misc-antenna = Антени
ui-models-misc-weapon = Озброєння
ui-models-misc-stowage = Зберігання
ui-models-misc-other = Інше

## ui.models.variant
ui-models-variant-dead = Уламки
ui-models-variant-skin = Вигляд

## ui.models.kind
ui-models-kind-ship = Кораблі
ui-models-kind-gun = Гармати
ui-models-kind-director = Командно-далекомірні пости
ui-models-kind-finder = Далекоміри
ui-models-kind-radar = Радари
ui-models-kind-catapult = Катапульти
ui-models-kind-aircraft = Літаки
ui-models-kind-projectile = Боєприпаси
ui-models-kind-misc = Різне
ui-models-kind-cap = Точки захоплення
ui-models-kind-other = Інше

## ui.models.sub_kind
ui-models-sub_kind-battleship = Лінкори
ui-models-sub_kind-cruiser = Крейсери
ui-models-sub_kind-destroyer = Есмінці
ui-models-sub_kind-aircraft_carrier = Авіаносці
ui-models-sub_kind-submarine = Підводні човни
ui-models-sub_kind-auxiliary = Допоміжні судна
ui-models-sub_kind-main_battery = Головний калібр
ui-models-sub_kind-secondary_battery = Допоміжний калібр
ui-models-sub_kind-anti_aircraft = ППО
ui-models-sub_kind-torpedo_tubes = Торпедні апарати
ui-models-sub_kind-depth_charge_launcher = Бомбомети
ui-models-sub_kind-missile_launcher = Ракетні установки
ui-models-sub_kind-search_radar = Оглядові радари
ui-models-sub_kind-fire_control_radar = Радари керування вогнем
ui-models-sub_kind-fighter = Винищувачі
ui-models-sub_kind-bomber = Бомбардувальники
ui-models-sub_kind-dive_bomber = Пікіруючі бомбардувальники
ui-models-sub_kind-scout = Розвідники
ui-models-sub_kind-torpedo = Торпеди
ui-models-sub_kind-bomb = Бомби
ui-models-sub_kind-rocket = Ракети
ui-models-sub_kind-depth_charge = Глибинні бомби
ui-models-sub_kind-mine = Міни
ui-models-sub_kind-missile = Керовані ракети
ui-models-sub_kind-jato = Стартові прискорювачі
ui-models-sub_kind-shell = Артилерійські снаряди

## ui.models.part
ui-models-part-hull = Корпус
ui-models-part-main_battery = Головний калібр
ui-models-part-secondaries = Допоміжний калібр
ui-models-part-anti_aircraft = ППО
ui-models-part-torpedoes = Торпеди
ui-models-part-directors = КДП
ui-models-part-finders = Далекоміри
ui-models-part-radars = Радари
ui-models-part-depth_charges = Глибинні бомби
ui-models-part-aircraft = Літаки
ui-models-part-other = Інше
ui-models-part-misc = Різне

## ui.model_view
ui-model_view-thickness_from_building = Товщина за { $building }
ui-model_view-thickness_from = Товщина за { $ship } ({ $hp })
ui-model_view-thickness_unknown = Товщина невідома: жоден корабель не несе цю модель
ui-model_view-thickness_other_ships = Інші кораблі
ui-model_view-export_title = Експорт моделі
ui-model_view-export_tooltip = Експортувати модель у файл GLB
ui-model_view-part_model = Модель: { $model }
ui-model_view-part_hardpoint = Точка кріплення: { $hardpoint }

## ui.model_view.part_group
ui-model_view-part_group-hull = Корпус
ui-model_view-part_group-main_battery = Головний калібр
ui-model_view-part_group-secondary_battery = Допоміжний калібр
ui-model_view-part_group-aa_guns = ППО
ui-model_view-part_group-torpedoes = Торпеди
ui-model_view-part_group-depth_charges = Глибинні бомби
ui-model_view-part_group-fire_control = Керування вогнем
ui-model_view-part_group-radar = Радари
ui-model_view-part_group-missiles = Ракетні установки
ui-model_view-part_group-decorations = Прикраси
ui-model_view-part_group-misc = Різне
ui-model_view-part_group-armor = Броня
ui-model_view-part_group-other = Інше

## ui.scene_problem
ui-scene_problem-cannot_show = Неможливо показати { $name }
ui-scene_problem-geometry_absent = Геометрії цієї моделі немає у файлах гри.
ui-scene_problem-model_unreadable = Не вдалося прочитати дані цієї моделі. Подробиці в журналі.
ui-scene_problem-ship_unreadable = Не вдалося прочитати дані цього корабля. Подробиці в журналі.
ui-scene_problem-no_meshes = Ця модель не має сіток.
ui-scene_problem-no_meshes_at_lod = Ця модель не має сіток на вибраному рівні деталізації.
ui-scene_problem-no_visible_surface = Ця модель не має видимої поверхні для малювання.
ui-scene_problem-section_stand_in = Ця секція корпусу не має власної геометрії. Корабель малює цю частину корпусу в іншій секції.

## ui.armor.option_tabs
ui-armor-option_tabs-label = Вкладки параметрів
ui-armor-option_tabs-ship = Корабель
ui-armor-option_tabs-layers = Шари
ui-armor-option_tabs-analysis = Аналіз
ui-armor-option_tabs-configuration = Конфігурація
ui-armor-option_tabs-hull_parts = Частини корпусу
ui-armor-option_tabs-tab_matches = { $tab }, збігів: { $count }
ui-armor-option_tabs-empty = Ніщо на цій вкладці не стосується показаної моделі.
ui-armor-option_tabs-no_choices = Ця модель не має корпусу, модуля, камуфляжу чи рівня деталізації для вибору.

## ui.armor.hidden_ship
ui-armor-hidden_ship-clan_rental = Кланова оренда
ui-armor-hidden_ship-other_class = Не клас кораблів

## ui.armor.textures
ui-armor-textures-title = Текстури
ui-armor-textures-hint = Гра читає файл у теці res_mods збірки замість запакованого файлу з тим самим шляхом. Клацніть текстуру правою кнопкою, щоб скопіювати цей шлях.
ui-armor-textures-under_pointer = Під курсором: { $material }
ui-armor-textures-reading = Читання текстур...
ui-armor-textures-summary = { $materials ->
    [one] { $materials } матеріал
    [few] { $materials } матеріали
    [many] { $materials } матеріалів
   *[other] { $materials } матеріалів
}, { $textures ->
    [one] { $textures } текстура
    [few] { $textures } текстури
    [many] { $textures } текстур
   *[other] { $textures } текстур
}
ui-armor-textures-no_material = Немає матеріалу
ui-armor-textures-unresolved = Шляху немає в assets.bin
ui-armor-textures-absent = Немає у встановлених пакетах
ui-armor-textures-unreadable = Не вдалося прочитати заголовок DDS
ui-armor-textures-unknown_format = Невідомий формат
ui-armor-textures-details = { $format }, { $size }, { $count ->
    [one] { $count } файл
    [few] { $count } файли
    [many] { $count } файлів
   *[other] { $count } файлів
}, { $bytes }
ui-armor-textures-role_albedo = Альбедо
ui-armor-textures-role_normal = Нормалі
ui-armor-textures-role_metal_gloss = Метал-глянець
ui-armor-textures-role_ambient_occlusion = Фонове затінення
ui-armor-textures-role_detail = Деталізація
ui-armor-textures-role_name_matched = Альбедо, знайдено за назвою файлу
ui-armor-textures-copy_path = Копіювати шлях
ui-armor-textures-copy_overrides = { $count ->
    [1] Копіювати шлях res_mods
    [one] Копіювати { $count } шлях res_mods
    [few] Копіювати { $count } шляхи res_mods
    [many] Копіювати { $count } шляхів res_mods
   *[other] Копіювати { $count } шляхів res_mods
}
ui-armor-textures-paths_copied = Скопійовано { $count ->
    [one] { $count } шлях
    [few] { $count } шляхи
    [many] { $count } шляхів
   *[other] { $count } шляхів
}
ui-armor-textures-no_build = Ігрові дані не завантажено, тому теку модів збірки невідомо.
ui-armor-textures-show_in_unpacker = Показати в розпакувальнику ресурсів
ui-armor-textures-show_textures = Показати текстури
ui-armor-textures-extract = Видобути файли...
ui-armor-textures-extract_title = Видобути файли текстур до
ui-armor-textures-extracting = Видобування файлів текстур...
ui-armor-textures-extracted = Видобуто { $count ->
    [one] { $count } файл
    [few] { $count } файли
    [many] { $count } файлів
   *[other] { $count } файлів
} до { $folder }
ui-armor-textures-extract_failed = Не вдалося видобути файли текстур: { $reason }
ui-armor-textures-replace_title = Замінити наявні файли?
ui-armor-textures-replace_description = { $count ->
    [one] { $count } з цих файлів уже є в { $folder }. Видобування замінить його.
    [few] { $count } з цих файлів уже є в { $folder }. Видобування замінить їх.
    [many] { $count } з цих файлів уже є в { $folder }. Видобування замінить їх.
   *[other] { $count } з цих файлів уже є в { $folder }. Видобування замінить їх.
}
ui-armor-textures-replace = Замінити

## ui.settings.mcp
ui-settings-mcp-enabled = Увімкнути сервер MCP
ui-settings-mcp-enabled_description = Надає реплеї та ігрові дані ШІ-асистентам через MCP. Показує перемикач у рядку стану.
ui-settings-mcp-start_on_launch = Запускати разом із програмою
ui-settings-mcp-start_on_launch_description = Запускає сервер під час відкриття WoWs Toolkit.
ui-settings-mcp-bind_address = Адреса прослуховування
ui-settings-mcp-bind_address_description = Петльова IP-адреса, на якій слухає сервер, наприклад 127.0.0.1 або ::1. Сервер доступний лише з цього комп'ютера.
ui-settings-mcp-port = Порт
ui-settings-mcp-port_description = TCP-порт для прослуховування. Обирається випадково під час першого увімкнення і зберігається.
ui-settings-mcp-port_unset = Обирається під час першого увімкнення
ui-settings-mcp-address_not_loopback = { $input } не є петльовою адресою. Сервер слухає лише на цьому комп'ютері, наприклад на 127.0.0.1.
ui-settings-mcp-address_invalid = { $input } не є IP-адресою
ui-settings-mcp-port_invalid = { $input } не є портом від 1 до 65535
ui-settings-mcp-port_in_use = Цей порт використовує інша програма. Оберіть інший порт.

## ui.mcp
ui-mcp-started = Сервер MCP працює за адресою { $url }
ui-mcp-copy_url = Копіювати URL
ui-mcp-start_failed = Не вдалося запустити сервер MCP: { $reason }
ui-mcp-port_in_use = порт { $port } на { $address } використовує інша програма
ui-mcp-no_watchdog = наглядач фонових завдань не працює
ui-mcp-status_running = Сервер MCP працює за адресою { $url }. Натисніть, щоб зупинити.
ui-mcp-status_starting = Сервер MCP запускається на { $address }
ui-mcp-status_failed = Сервер MCP не запустився. Натисніть, щоб повторити.
ui-mcp-status_stopped = Сервер MCP зупинено. Натисніть, щоб запустити.

## ui.settings.local_api
ui-settings-local_api-enabled = Увімкнути локальний API
ui-settings-local_api-enabled_description = Надавати програмам на цьому комп'ютері поточний бій, відомості про кораблі, переклади гри та проіндексовані реплеї через HTTP і WebSocket. Якщо увімкнено, запускається разом із програмою.
ui-settings-local_api-port = Порт
ui-settings-local_api-port_description = TCP-порт для прослуховування. Доступ до API має лише цей комп'ютер.
ui-settings-local_api-docs = Документація API
ui-settings-local_api-docs_description = Кінцеві точки, формати повідомлень і приклади.

## ui.local_api
ui-local_api-started = Локальний API працює за адресою { $url }
ui-local_api-start_failed = Не вдалося запустити локальний API: { $reason }

## ui.launcher.opt_in
ui-launcher-opt_in-setting = Увімкнути запуск гри
ui-launcher-opt_in-description = Грайте у World of Warships з Toolkit у Linux, увійшовши з обліковим записом Wargaming.
ui-launcher-opt_in-title = Увімкнути запуск гри?
ui-launcher-opt_in-notice_account = Використовуючи функцію запуску, ви визнаєте, що ця функція не є сценарієм, який підтримує розробник гри. Ви вводите свій пароль безпосередньо в цю програму, яка, якщо ви їй не довіряєте, може бути використана для викрадення вашого облікового запису (хоча розробник програми не бажає цього робити).
ui-launcher-opt_in-notice_reports = Крім того, ви визнаєте, що, використовуючи цю функцію, не повідомлятимете розробнику гри про графічні помилки чи помилки стабільності, якщо тільки ви справді не вважаєте, що це міжплатформна проблема, яка стосується НЕ ЛИШЕ Linux.
ui-launcher-opt_in-continue = Продовжити
ui-launcher-opt_in-cancel = Скасувати

## ui.launcher.keyring
ui-launcher-keyring-unencrypted = Ваш вхід зберігається без шифрування в теці даних застосунку, бо немає жодного постачальника Secret Service (наприклад, GNOME Keyring, KeePassXC або KDE Wallet).
ui-launcher-keyring-how = Як зберегти шифрування
ui-launcher-keyring-how_detail = Установіть і запустіть постачальника Secret Service, наприклад GNOME Keyring, KeePassXC або KDE Wallet, а потім перезапустіть Toolkit. Збережені входи буде перенесено до нього.
ui-launcher-keyring-unlock_hint = Системне сховище ключів може попросити розблокування, щоб Toolkit міг прочитати збережений вхід.

## ui.launcher.play
ui-launcher-play-play = Грати
ui-launcher-play-play_through_steam = Грати через Steam
ui-launcher-play-set_up_game = Налаштувати гру
ui-launcher-play-set_up_runner = Налаштувати Proton
ui-launcher-play-sign_in_again = Увійти знову
ui-launcher-play-update = Оновити { $size }
ui-launcher-play-updating = Оновлення { $percent }%
ui-launcher-play-updating_unknown = Оновлення
ui-launcher-play-paused = Призупинено
ui-launcher-play-starting = Запуск...
ui-launcher-play-running = Запущено
ui-launcher-play-in_battle = У бою
ui-launcher-play-menu = Облікові записи та параметри гри

## ui.launcher.popover
ui-launcher-popover-game = World of Warships
ui-launcher-popover-no_install = Встановлення гри не задано.
ui-launcher-popover-update_available = Доступне оновлення
ui-launcher-popover-check_failed = Не вдалося перевірити оновлення
ui-launcher-popover-accounts = Облікові записи
ui-launcher-popover-no_accounts = Облікових записів ще немає. Додайте один, щоб грати з входом.
ui-launcher-popover-close_to_switch = Закрийте гру, щоб змінити обліковий запис.
ui-launcher-popover-default = Типовий
ui-launcher-popover-ready = Готово
ui-launcher-popover-restoring = Перевірка...
ui-launcher-popover-not_saved = Не збережено
ui-launcher-popover-unencrypted = Збережено без шифрування
ui-launcher-popover-keyring_locked = Сховище ключів заблоковано: розблокуйте його, щоб відновити збережені входи
ui-launcher-popover-forget = Видалити
ui-launcher-popover-sign_out = Вийти
ui-launcher-popover-expires_in = Спливає через { $duration }
ui-launcher-popover-expired = Сесія завершилась
ui-launcher-popover-expiry_unknown = Термін невідомий
ui-launcher-popover-make_default = Зробити типовим
ui-launcher-popover-account_actions = Дії з обліковим записом
ui-launcher-popover-play_anyway = Все одно грати
ui-launcher-popover-play_safe_mode = Грати в безпечному режимі
ui-launcher-popover-add_account = Додати обліковий запис...
ui-launcher-popover-game_settings = Налаштування гри...
ui-launcher-popover-installs = Встановлення та налаштування...
ui-launcher-popover-open_replay = Відкрити реплей у грі...

## ui.launcher.palette
ui-launcher-palette-play = Грати
ui-launcher-palette-play_as = Грати як { $nickname } ({ $realm })
ui-launcher-palette-game_settings = Налаштування гри
ui-launcher-palette-add_account = Додати обліковий запис
ui-launcher-palette-update = Оновити World of Warships
ui-launcher-palette-open_replay = Відкрити реплей у грі

## ui.launcher.installs
ui-launcher-installs-toolkit = Каталог гри для Toolkit
ui-launcher-installs-played = Використовується типовим обліковим записом
ui-launcher-installs-play_from = Грати звідси
ui-launcher-installs-update = Оновити

## ui.launcher.wgc_login
ui-launcher-wgc_login-label = Використовувати вхід Wargaming
ui-launcher-wgc_login-about = Запускає це встановлення Steam через вхід Toolkit замість Steam. Налаштування та реплеї зберігаються окремо від запусків через Steam. Гаманець Steam, досягнення та час у грі в цьому режимі не працюють.
ui-launcher-wgc_login-steam_accounts = Обліковим записам, створеним через Steam, потрібні адреса ел. пошти та пароль. Спочатку додайте їх у керуванні обліковим записом Wargaming.
ui-launcher-wgc_login-steam_accounts_link = Як додати ел. пошту та пароль
ui-launcher-wgc_login-ready = Файли Game Center готові
ui-launcher-wgc_login-fetchable = Після ввімкнення буде завантажено файли Game Center від WG для цієї версії ({ $size }).
ui-launcher-wgc_login-downloading = Завантаження файлів Game Center: { $percent }%
ui-launcher-wgc_login-downloading_unknown = Завантаження файлів Game Center
ui-launcher-wgc_login-checking = Пошук файлів Game Center для цієї версії...
ui-launcher-wgc_login-needs_sign_in = Спочатку додайте обліковий запис Wargaming до Toolkit.
ui-launcher-wgc_login-unavailable = Недоступно для цієї версії: { $error }

## ui.launcher.replay
ui-launcher-replay-no_install = Немає встановлення з версією гри { $build }. Збережіть або встановіть копію цієї версії, щоб переглянути цей реплей.

## ui.launcher.setup
ui-launcher-setup-title = Налаштування World of Warships
ui-launcher-setup-game = Гра
ui-launcher-setup-proton = Proton
ui-launcher-setup-accounts = Облікові записи
ui-launcher-setup-replays = Реплеї
ui-launcher-setup-game_question = Яку копію гри має використовувати Toolkit?
ui-launcher-setup-none_found = На цьому комп'ютері не знайдено встановлень.
ui-launcher-setup-choose_folder = Вибрати теку...
ui-launcher-setup-install_new = Встановити нову копію...
ui-launcher-setup-proton_explain = У Linux гра запускається через Proton: зі Steam, якщо Steam установлено, інакше через umu-run.
ui-launcher-setup-proton_ready = Proton знайдено.
ui-launcher-setup-accounts_explain = Увійдіть в облікові записи Wargaming, якими ви граєте. Кнопка "Грати" виконує вхід у гру з типовим обліковим записом.
ui-launcher-setup-replays_explain = Гра видаляє найстаріші реплеї, коли їх накопичується стільки.
ui-launcher-setup-skip = Пропустити налаштування
ui-launcher-setup-back = Назад
ui-launcher-setup-next = Далі
ui-launcher-setup-done = Готово

## ui.launcher.game_settings
ui-launcher-game_settings-title = Налаштування гри
ui-launcher-game_settings-build = версія { $build }
ui-launcher-game_settings-display = Екран
ui-launcher-game_settings-graphics = Графіка
ui-launcher-game_settings-sound = Звук
ui-launcher-game_settings-replays = Реплеї
ui-launcher-game_settings-locked = Гру запущено. Під час виходу вона перезаписує ці файли, тому до того часу вони доступні лише для читання.
ui-launcher-game_settings-footer = Записується у файли налаштувань гри. Резервну копію збережено.
ui-launcher-game_settings-cancel = Скасувати
ui-launcher-game_settings-save = Зберегти
ui-launcher-game_settings-saved = Налаштування гри збережено.
ui-launcher-game_settings-no_install = Встановлення гри не задано.
ui-launcher-game_settings-window_mode = Режим вікна
ui-launcher-game_settings-windowed = У вікні
ui-launcher-game_settings-borderless = Без рамки
ui-launcher-game_settings-fullscreen = Повноекранний
ui-launcher-game_settings-monitor = Монітор
ui-launcher-game_settings-monitor_name = Назва монітора
ui-launcher-game_settings-resolution = Повноекранна роздільна здатність
ui-launcher-game_settings-width = Ширина
ui-launcher-game_settings-height = Висота
ui-launcher-game_settings-refresh = Частота оновлення
ui-launcher-game_settings-display_rate = Частота екрана
ui-launcher-game_settings-vsync = Вертикальна синхронізація
ui-launcher-game_settings-ui_scale = Масштаб інтерфейсу
ui-launcher-game_settings-battle_fps = Обмеження частоти кадрів у бою
ui-launcher-game_settings-port_fps = Обмеження частоти кадрів у порту
ui-launcher-game_settings-unlimited = Без обмежень
ui-launcher-game_settings-skip_intro = Пропускати вступне відео
ui-launcher-game_settings-master = Загальна гучність
ui-launcher-game_settings-music_port = Музика в порту
ui-launcher-game_settings-music_battle = Музика в бою
ui-launcher-game_settings-preset = Пресет
ui-launcher-game_settings-antialiasing = Згладжування
ui-launcher-game_settings-textures = Якість текстур
ui-launcher-game_settings-filtering = Фільтрація текстур
ui-launcher-game_settings-shadows = Якість тіней
ui-launcher-game_settings-graphics_note = Змінюйте графіку в грі. Вона перевіряє її відповідність вашому обладнанню.
ui-launcher-game_settings-replays_kept = Скільки реплеїв зберігати
ui-launcher-game_settings-replays_kept_zero = Зберігайте принаймні один реплей.
ui-launcher-game_settings-versioned = Сортувати реплеї за версією гри
ui-launcher-game_settings-replays_note = Записується в res_mods цієї версії. Безпечний режим цього не використовує.
ui-launcher-game_settings-absent = Не задано у файлах гри
ui-launcher-game_settings-unrecognized = Невідоме значення: { $value }
ui-launcher-game_settings-not_a_number = { $field }: введіть число.

## ui.settings.launcher
ui-settings-launcher-installs = Встановлення гри
ui-settings-launcher-installs_description = Встановлення гри, які лаунчер запускає та оновлює.
ui-settings-launcher-runner = Proton (Linux)
ui-settings-launcher-runner_description = Як гра запускається в Linux. Proton Experimental або найновіший Proton зі Steam знаходиться автоматично, інакше використовується umu-run.
ui-settings-launcher-launch_args = Аргументи запуску
ui-settings-launcher-launch_args_description = Додаткові аргументи командного рядка для гри, по одному на рядок.
ui-settings-launcher-environment = Середовище
ui-settings-launcher-environment_description = Змінні середовища для гри, KEY=VALUE, по одній на рядок.
ui-settings-launcher-safe_mode_args = Аргументи безпечного режиму
ui-settings-launcher-safe_mode_args_description = Аргументи, що додаються під час гри в безпечному режимі, по одному на рядок.
