# You are encouraged to suggest edits to this file on GitHub by either filing
# an issue, editing the file directly and creating a pull request, or just
# mentioning it in the Discord.
## meta
meta-language_name = Español (LA)

## dialog
dialog-continue_in_english = Continuar en inglés
dialog-continue_in_language = Continuar en español
dialog-select_language = Seleccionar idioma
dialog-machine_translation_warning = La mayoría de las traducciones fueron generadas automáticamente y pueden ser inexactas.

## ui.tabs
ui-tabs-unpacker = Desempaquetador de recursos
ui-tabs-settings = Configuración
ui-tabs-replay_parser = Inspector de repeticiones
ui-tabs-player_tracker = Rastreador de jugadores
ui-tabs-armor_viewer = Visor de blindaje
ui-tabs-model_viewer = Visor de modelos
ui-tabs-stats = Estadísticas
ui-tabs-directory_stats = Estadísticas de { $dir }
ui-tabs-close_directory_stats = Cerrar estadísticas del directorio
ui-tabs-search_stats = Estadísticas: { $query }
ui-tabs-close_search_stats = Cerrar estadísticas de la búsqueda
ui-tabs-search = Búsqueda
ui-tabs-search_these_replays_unavailable = Estas repeticiones aún no han sido indexadas
ui-tabs-zoom_in_panel = Acercar
ui-tabs-zoom_out_panel = Alejar
ui-tabs-close_panel = Cerrar
ui-tabs-close_tab = Cerrar
ui-tabs-close_other_tabs = Cerrar las demás
ui-tabs-close_tabs_to_the_right = Cerrar las de la derecha

## ui.buttons
ui-buttons-yes = Sí
ui-buttons-no = No
ui-buttons-send_replays = Enviar repeticiones
ui-buttons-send_build_data = Enviar solo datos de build
ui-buttons-send_nothing = No enviar nada
ui-buttons-switch_to_replays = Cambiar a repeticiones
ui-buttons-keep_current = Mantener configuración actual
ui-buttons-stop = Detener
ui-buttons-copy = Copiar
ui-buttons-cancel = Cancelar
ui-buttons-continue_ = Continuar
ui-buttons-install_update = Instalar actualización
ui-buttons-view_release = Ver lanzamiento
ui-buttons-clear_settings = Borrar configuración
ui-buttons-more_options = Más opciones
ui-buttons-create_issue = Crear reporte
ui-buttons-discord = Discord
ui-buttons-github = GitHub
ui-buttons-view_github = Ver proyecto en GitHub
ui-buttons-choose = Elegir...
ui-buttons-reset = Restablecer
ui-buttons-clear = Borrar
ui-buttons-select_all = Seleccionar todo
ui-buttons-download = Descargar
ui-buttons-retry = Reintentar

## ui.menu
ui-menu-file = Archivo
ui-menu-check_updates = Buscar actualizaciones
ui-menu-about = Acerca de
ui-menu-quit = Salir

## ui.windows
ui-windows-build_consent = Consentimiento de recopilación de builds
ui-windows-replay_migration = Cambiar a compartir repeticiones
ui-windows-crash_detected = Cierre inesperado detectado
ui-windows-update_available = Actualización disponible
ui-windows-network_warning = Advertencia de red
ui-windows-download_game_data = Descargar datos del juego
ui-windows-error = Error
ui-windows-software_encode = Sin codificador de video por GPU
ui-windows-about = Acerca de
ui-windows-tactics_board = Pizarra táctica
ui-windows-minimize = Minimizar
ui-windows-maximize = Maximizar
ui-windows-restore = Restaurar
ui-windows-close = Cerrar

## ui.dialogs
ui-dialogs-build_consent_message = ¿Te gustaría enviar información de builds de jugadores de batallas clasificatorias y aleatorias al desarrollador? Esta recopilación de datos ayuda a la comunidad a analizar builds de jugadores en masa. Puedes darte de baja en cualquier momento en la configuración.
ui-dialogs-replay_migration_message = Toolkit ahora puede compartir repeticiones completas, lo que permite un análisis de emparejamiento mucho más detallado que los datos de build por sí solos. Las batallas en las que juegas un barco de prueba no se comparten. ¿Te gustaría cambiar a compartir repeticiones en bruto?
ui-dialogs-crash_message = Parece que WoWs Toolkit se cerró inesperadamente la última vez que se ejecutó. Si deseas reportar este problema, publica un reporte en GitHub o únete al servidor de Discord y proporciona la información de abajo.
ui-dialogs-crash_clear_settings = Si por algún motivo los datos almacenados por la aplicación pueden ser responsables, puedes intentar borrar la configuración presionando el botón de abajo. Esto borrará toda la configuración. Los jugadores rastreados se conservan. Tus repeticiones y datos de WoWs estarán seguros.
ui-dialogs-update_message = La versión { $tag } de WoWs Toolkit está disponible
ui-dialogs-update_notes = Notas de la versión
ui-dialogs-update_asset_pending = La descarga para Windows aún no está disponible. Consulta el lanzamiento para ver el estado de la compilación.
ui-dialogs-update_windows_only = Actualización disponible, pero solo Windows es compatible en este momento.
ui-dialogs-p2p_warning = Las sesiones colaborativas usan redes P2P. Otros usuarios en la sesión pueden ver tu dirección IP.
ui-dialogs-software_encode_message = No se encontró un codificador de video por GPU compatible, así que esta exportación se codificará por software. Es mucho más lento y una batalla larga puede tardar varios minutos.
ui-dialogs-download_game_data_intro = Algunas repeticiones necesitan datos del juego que no están instalados. Elige las builds a descargar.
ui-dialogs-download_build_row = Versión { $version } (build { $build })
ui-dialogs-download_replays_needing = necesaria para { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
}
ui-dialogs-download_availability_exact = publicada
ui-dialogs-download_availability_nearest = sin coincidencia exacta, la más cercana es { $version } (build { $build })
ui-dialogs-download_availability_unpublished = nunca publicada
ui-dialogs-download_availability_unreachable = publicada, pero no se pudo leer su lista de archivos
ui-dialogs-download_plan_pending = Calculando qué hay que descargar...
ui-dialogs-download_objects_to_fetch = Objetos a descargar para las builds marcadas: { $count }
ui-dialogs-download_plan_failed = No se pudo determinar qué hay que descargar
ui-dialogs-download_plan_no_cache_dir = No hay un directorio de caché de datos del juego configurado. Elige uno en Configuración e inténtalo de nuevo.
ui-dialogs-file_dialog_failed = No se pudo abrir el diálogo de archivos: { $reason }

## ui.labels
ui-labels-error_occurred = Ocurrió un error:
ui-labels-made_by = Hecho por landaire.
ui-labels-credits = Gracias a Trackpad, TTaro, lkolbly por sus contribuciones.
ui-labels-pr_credits = Datos y fórmula de cálculo del rating personal (PR) proporcionados por WoWs Numbers.
ui-labels-suppress_warning = No mostrar de nuevo
ui-labels-more_info = Más información
ui-labels-app_version = Versión { $version }
ui-labels-project_license = WoWs Toolkit se distribuye bajo la licencia { $license }.
ui-labels-third_party_notices = Avisos de terceros
ui-labels-notices_search_hint = Buscar avisos
ui-labels-no_matching_notices = Ningún aviso coincide con la búsqueda.

## ui.messages
ui-messages-bug_report_info_copied = Se copió la información para el informe de errores.
ui-messages-update_downloading = Descargando la actualización: { $read } de { $total }
ui-messages-update_downloading_unknown = Descargando la actualización: { $read } hasta ahora
ui-messages-app_up_to_date = La aplicación está actualizada
ui-messages-checking_app_updates = Buscando actualizaciones de la aplicación...
ui-messages-update_starting = Descargando la actualización...
ui-messages-update_check_failed = Error al buscar actualizaciones
ui-messages-game_data_loaded = Datos del juego cargados correctamente
ui-messages-no_replays_detected = No se detectaron repeticiones. ¿Tu directorio de WoWs está configurado correctamente?
ui-messages-game_data_builds_downloaded = Datos del juego descargados para { $count ->
    [one] { $count } build
   *[other] { $count } builds
}
ui-messages-game_data_download_failed = No se pudieron descargar los datos del juego
ui-messages-game_data_up_to_date = Los datos del juego están actualizados
ui-messages-game_data_updates_available = { $count ->
    [one] { $count } build en caché tiene datos más recientes disponibles
   *[other] { $count } builds en caché tienen datos más recientes disponibles
}
ui-messages-game_data_cache_valid = La caché de datos del juego es válida y coincide con el repositorio remoto
ui-messages-game_data_cache_invalid = { $count ->
    [one] { $count } build en caché está desactualizada o corrupta
   *[other] { $count } builds en caché están desactualizadas o corruptas
}
ui-messages-replay_load_failed = Error al cargar la repetición
ui-messages-twitch_token_invalid = El token de Twitch es inválido o expiró. Actualízalo en Configuración.
ui-messages-wows_dir_invalid = El directorio de World of Warships no es válido. Verifica la ruta en Configuración.
ui-messages-graphics_fallback = La ventana no se dibujó en un inicio anterior, así que ahora la dibuja el procesador en lugar de la tarjeta gráfica. Puede ir más lento.
ui-messages-graphics_fallback_retry = Usar la tarjeta gráfica la próxima vez
ui-messages-replay_spam_protection = Desconectado: el anfitrión está abriendo repeticiones demasiado rápido
ui-messages-wows_dir_not_set = El directorio de World of Warships no está configurado
ui-messages-constants_version_mismatch =
    La versión del archivo de mapeo de datos de repetición no coincide con la versión del juego.
    Los resultados posteriores a la batalla pueden no ser precisos. Ten paciencia mientras los mantenedores del proyecto actualizan el mapeo en el servidor.
ui-messages-session_started = Sesión iniciada
ui-messages-user_joined = { $name } se unió
ui-messages-user_timeout = { $name } se desconectó por inactividad
ui-messages-user_left = { $name } se fue
ui-messages-session_ended = Sesión finalizada
ui-messages-session_error = Error de sesión: { $msg }
ui-messages-connected_to_session = Conectado a la sesión
ui-messages-host_opened_replay = El anfitrión abrió una repetición: { $name }
ui-messages-host_closed_replay = El anfitrión cerró una repetición
ui-messages-session_rejected = Sesión rechazada: { $reason }
ui-messages-drop_not_a_replay = Ese no es un archivo de repetición
ui-messages-drop_not_replays = Esos no son archivos de repetición
ui-messages-drop_skipped = Se { $count ->
    [one] omitió { $count } archivo soltado que no es una repetición ni una carpeta
   *[other] omitieron { $count } archivos soltados que no son repeticiones ni carpetas
}
ui-messages-log_copied = Se copiaron { $bytes } KB de { $file } al portapapeles
ui-messages-log_copy_failed = No se pudo leer un archivo de registro: { $error }
ui-messages-log_not_found = No se encontró ningún archivo de registro en { $dir }

## stat
stat-damage = Daño
stat-spotting_damage = Daño por avistamiento
stat-frags = Bajas
stat-raw_xp = XP bruto
stat-base_xp = XP base
stat-win_rate = Tasa de victorias
stat-personal_rating = Rating personal
stat-match_contribution = Contribución a la batalla
stat-capture_points = Puntos de captura
stat-planes_shot_down = Aviones derribados
stat-anti_air_damage = Daño antiaéreo
stat-survival_rate = Tasa de supervivencia
stat-torpedoes_spotted = Torpedos detectados
stat-avg_pr = PR promedio
stat-avg_prefix = Prom. { $name }
stat-net_credits = Créditos netos
stat-gross_credits = Créditos obtenidos
stat-battle_cost = Costo de la batalla
stat-base_credits = Créditos base
stat-ship_xp = XP del barco
stat-free_xp = XP libre
stat-commander_xp = XP de comandante

## chart
chart-combined = Combinado
chart-combined_suffix = (Combinado)
chart-rolling_average_suffix = (Promedio móvil)

## confirm
confirm-open_in_game = Esto iniciará World of Warships. ¿Continuar?
confirm-clear_all_session_stats = Esto borrará todas las estadísticas de sesión. ¿Continuar?
confirm-set_as_session_stats = Esto reemplazará tus estadísticas de sesión actuales. ¿Continuar?

## error
error-file_watcher_creation = Error al crear el observador de archivos: { $error }
error-replay_dir_watch = Error al observar el directorio de repeticiones: { $error }

## ui.settings.app
ui-settings-app-check_for_updates = Buscar actualizaciones al iniciar
ui-settings-app-enable_logging = Habilitar registro (se aplica al reiniciar)
ui-settings-app-enable_logging_tooltip = Escribir registros de depuración en un archivo en el directorio de datos de la aplicación. Útil para solucionar problemas.
ui-settings-app-data_sharing_mode = Compartir datos (batallas clasificatorias y aleatorias)
ui-settings-app-theme = Tema
ui-settings-app-theme_system = Sistema
ui-settings-app-theme_dark = Oscuro
ui-settings-app-theme_light = Claro
ui-settings-app-code_integrity = Bloquear código sin firmar (se aplica al reiniciar)
ui-settings-app-code_integrity_tooltip = Impide cargar código que Microsoft no haya firmado, lo que mantiene fuera de esta aplicación los overlays, las herramientas de captura y las utilidades de audio. Esos son una causa común de cierres inesperados y bloqueos durante el renderizado. Los controladores gráficos están firmados a través de Windows y siguen funcionando. Esto no se puede desactivar una vez iniciada la sesión, así que un cambio se aplica en el siguiente inicio. Automático lo omite cuando tienes instalado un método de entrada de terceros, que de otro modo sería bloqueado. Ten en cuenta que las demás protecciones siguen activas sin importar esta opción; ejecuta con --no-hardening para desactivarlas todas.
ui-settings-app-code_integrity_automatic = Automático
ui-settings-app-code_integrity_always = Siempre
ui-settings-app-code_integrity_never = Nunca
ui-settings-app-language = Idioma
ui-settings-app-open_data_dir_tooltip = Abre la carpeta de datos de la aplicación (configuración, registros, datos en caché) en tu explorador de archivos.
ui-settings-app-proxy_url = Proxy HTTP
ui-settings-app-proxy_url_hint_live = host:puerto, o déjalo vacío para usar la configuración de proxy del sistema

## ui.settings.wows
ui-settings-wows-description = Ruta a tu instalación de World of Warships
ui-settings-wows-directory_hint = Directorio de World of Warships
ui-settings-wows-browse = Examinar...

## ui.settings.wows.cache
ui-settings-wows-cache-heading = Caché de datos del juego
ui-settings-wows-cache-description = Datos del juego extraídos, para que las repeticiones de builds anteriores sigan abriéndose
ui-settings-wows-cache-auto_dump = Guardar datos del juego para compatibilidad con repeticiones antiguas
ui-settings-wows-cache-browse = Explorar
ui-settings-wows-cache-open_folder = Abrir carpeta
ui-settings-wows-cache-delete_old = Eliminar versiones antiguas
ui-settings-wows-cache-stats = Caché de datos: { $size } en { $count ->
    [one] { $count } versión
   *[other] { $count } versiones
}
ui-settings-wows-cache-check_updates = Buscar actualizaciones
ui-settings-wows-cache-actions = Acciones de caché
ui-settings-wows-cache-actions_tooltip = Buscar actualizaciones o validar las builds en caché
ui-settings-wows-cache-update_all = Actualizar todo
ui-settings-wows-cache-updates_available = { $count ->
    [one] { $count } build en caché tiene datos más recientes disponibles
   *[other] { $count } builds en caché tienen datos más recientes disponibles
}
ui-settings-wows-cache-validate = Validar caché
ui-settings-wows-cache-repair = Reparar
ui-settings-wows-cache-repair_needed = { $count ->
    [one] { $count } build en caché está desactualizada o corrupta
   *[other] { $count } builds en caché están desactualizadas o corruptas
}

## ui.settings.replay
ui-settings-replay-column_visibility_description = Elige qué columnas de jugador aparecen en la tabla de resultados de la repetición. También puedes hacer clic derecho en cualquier encabezado de columna.
ui-settings-replay-show_damage_dealt_bar = Mostrar barra de daño infligido
ui-settings-replay-show_damage_received_bar = Mostrar barra de daño recibido
ui-settings-replay-show_nation_flags = Mostrar banderas de nación
ui-settings-replay-enable_previews = Mostrar vista previa del minimapa al pasar el cursor
ui-settings-replay-enable_previews_tooltip = Al pasar el cursor sobre una repetición, esta se lee y se reproduce en segundo plano para generar una vista previa del minimapa en bucle. Desactívalo si tu almacenamiento es lento.
ui-settings-replay-auto_export_data = Exportación automática de datos
ui-settings-replay-export_path_hint = Directorio de exportación automática de datos
ui-settings-replay-export_path_missing = El directorio no existe. No se pueden exportar datos a él.
ui-settings-replay-index_all_replays = Indexar todas las repeticiones
ui-settings-replay-current_path = Ruta actual de repeticiones
ui-settings-replay-hide_test_ship_stats = Ocultar estadísticas de barcos de prueba en la lista de repeticiones
ui-settings-replay-hide_test_ship_stats_description = La lista de repeticiones muestra NDA en lugar de las cifras de batallas jugadas con barcos de prueba
ui-settings-replay-grouping_description = Agrupa la lista de repeticiones por fecha, por barco o sin agrupar
ui-settings-replay-row_elements_description = Qué detalles muestra cada fila de la lista de repeticiones

## ui.settings.stats
ui-settings-stats-session_scope_description = Qué batallas cuentan las estadísticas de sesión: las que juegas y agregas a mano, o todas las batallas desde que se abrió la aplicación
ui-settings-stats-card_sections = Secciones de la tarjeta de estadísticas
ui-settings-stats-card_sections_description = Qué secciones muestra la tarjeta de estadísticas e incluye su imagen

## ui.settings.renderer
ui-settings-renderer-suppress_software_encode = No mostrar la advertencia de codificación por software
ui-settings-renderer-suppress_software_encode_description = Inicia una exportación de video sin advertir antes que no se encontró un codificador de video por GPU
ui-settings-renderer-layers = Visualización predeterminada
ui-settings-renderer-layers_description = Lo que muestra una nueva vista del renderizador. Guardar como predeterminado en el renderizador también escribe estos valores.
ui-settings-renderer-own_ship_ranges = Alcances del barco propio
ui-settings-renderer-own_ship_ranges_description = Los círculos de alcance con los que se abre el barco del jugador que grabó
ui-settings-renderer-export_timing_description = Ajusta un video exportado a una duración o reproduce la batalla a una velocidad
ui-settings-renderer-codec_description = El códec con el que se codifica una exportación. Automático elige el mejor que puede usar este equipo.

## ui.settings.tracker
ui-settings-tracker-view_mode = Vista de la partida actual
ui-settings-tracker-view_mode_description = Cuánto de cada jugador muestra la lista de la partida actual
ui-settings-tracker-win_rate_mode = Cifras de la partida actual
ui-settings-tracker-win_rate_mode_description = Si las cifras de la lista abarcan toda la cuenta de cada jugador o solo el barco en el que está

## ui.settings.unpacker
ui-settings-unpacker-output_dir = Directorio de salida de extracción
ui-settings-unpacker-output_dir_description = Dónde escribe el Desempaquetador de recursos los archivos extraídos

## ui.settings.session
ui-settings-session-display_name = Nombre visible
ui-settings-session-suppress_ip_warning = No mostrar advertencia de dirección IP P2P
ui-settings-session-ip_warning_tooltip = Las sesiones colaborativas usan redes P2P. Otros usuarios en la sesión pueden ver tu dirección IP.
ui-settings-session-disable_auto_open = Desactivar apertura automática de ventanas de sesión
ui-settings-session-auto_open_tooltip = Cuando está activado, las ventanas de sesión (repeticiones, pizarras tácticas) no se abrirán automáticamente. Aún puedes abrirlas desde el menú de sesión.

## ui.settings.twitch
ui-settings-twitch-get_token = Obtener token de inicio de sesión
ui-settings-twitch-get_token_tooltip = Usamos la página de inicio de sesión de Chatterino ya que proporciona un token con los permisos necesarios (básicamente un token de moderador con permisos de chat), y elimina la necesidad de que el desarrollador de WoWs Toolkit aloje su propia página de inicio de sesión que tendría el mismo resultado.
ui-settings-twitch-paste_token_no_token = Pegar token (sin token)
ui-settings-twitch-paste_token_tooltip = Lee la credencial del portapapeles
ui-settings-twitch-paste_token_valid = Pegar token (token válido)
ui-settings-twitch-paste_token_unvalidated = Verificando token
ui-settings-twitch-paste_token_invalid = Pegar token (token inválido / expirado)
ui-settings-twitch-paste_token_unavailable = Pegar token (no se pudo verificar)
ui-settings-twitch-monitored_channel = Canal monitoreado (por defecto el propio)
ui-settings-twitch-channel_not_found = Twitch no tiene ningún canal llamado { $channel }. En su lugar se monitorea tu propio canal.
ui-settings-twitch-not_moderator = La cuenta con la que iniciaste sesión no es moderadora de este canal, por lo que no se puede leer su chat.
ui-settings-twitch-signed_in_as = Sesión iniciada como { $who }

## ui.replay
ui-replay-copy_bug_report_info = Copiar información para el informe de errores
ui-replay-match_age = hace { $age }
ui-replay-listing_caption = Repeticiones
ui-replay-loading_game_data_version = Cargando datos del juego para { $version }...
ui-replay-spectator = Espectador
ui-replay-loading = Cargando...
ui-replay-preview_loading = Generando vista previa...
ui-replay-preview_no_game_data = No hay datos del juego para la versión de cliente { $value }
ui-replay-preview_unreadable_because = No se pudo leer esta repetición: { $value }
ui-replay-preview_unwalkable = No se pudo recorrer la batalla de esta repetición: { $value }
ui-replay-preview_unknown_version = Esta repetición reporta una versión de cliente ilegible: { $value }
ui-replay-preview_no_map = No hay datos de mapa para { $value }
ui-replay-preview_render_failed = No se pudo dibujar la vista previa: { $value }
ui-replay-preview_panicked = La vista previa se detuvo por un error interno: { $value }
ui-replay-incomplete_results = Resultados de partida incompletos
ui-replay-incomplete_results_tooltip = La repetición aún no tiene resultados de fin de partida. Los datos se recargarán automáticamente cuando la partida termine y se agreguen los resultados.
ui-replay-no_chat = No se enviaron mensajes de chat en esta repetición
ui-replay-chat_copy_all = Copiar todo
ui-replay-chat_save_to_file = Guardar en archivo
ui-replay-chat_save_title = Guardar chat de la partida
ui-replay-export_results_title = Exportar resultados
ui-replay-export_chat_save = Chat: Guardar en archivo
ui-replay-export_chat_copy = Chat: Copiar
ui-replay-results_exported = Resultados exportados
ui-replay-results-victory = Victoria
ui-replay-results-defeat = Derrota
ui-replay-results-draw = Empate
ui-replay-chat_saved = Chat guardado en { $path }
ui-replay-chat_save_failed = No se guardó el chat: { $error }
ui-replay-team_damage = Daño al equipo:{" "}
ui-replay-team_share = { $pct } del total del equipo ({ $team })
ui-replay-economics-premium = Cuenta premium
ui-replay-economics-premium_none = Ninguna
ui-replay-economics-premium_wargaming = Wargaming Premium
ui-replay-economics-premium_warships = Warships Premium
ui-replay-economics-base_credits = Créditos base
ui-replay-economics-battle_credits = Con premium
ui-replay-economics-bonuses = Bonificaciones
ui-replay-economics-compensation = Compensación
ui-replay-economics-penalty = Penalización
ui-replay-economics-gross_credits = Créditos obtenidos
ui-replay-economics-service = Mantenimiento
ui-replay-economics-resupply = Munición y consumibles
ui-replay-economics-camouflage = Camuflaje
ui-replay-economics-signals = Señales
ui-replay-economics-economic_bonuses = Bonificaciones económicas
ui-replay-economics-doubloons = Doblones gastados
ui-replay-economics-battle_cost = Costo de la batalla
ui-replay-economics-net_credits = Créditos netos
ui-replay-economics-base_xp = XP base
ui-replay-economics-ship_xp = XP del barco
ui-replay-economics-free_xp = XP libre
ui-replay-economics-commander_xp = XP de comandante
ui-replay-hide_my_stats = Ocultar mis estadísticas de barcos de prueba
ui-replay-open_manually = Abrir archivo de repetición manualmente...
ui-replay-open_directory = Abrir directorio de repeticiones...
ui-replay-search_these_replays = Buscar en estas repeticiones
ui-replay-import_constants = Importar archivo constants.json...
ui-replay-contributing = Aportando { $done } de { $total ->
    [one] { $total } repetición
   *[other] { $total } repeticiones
}
ui-replay-contributed = Se aportaron { $sent } de { $total ->
    [one] { $total } repetición
   *[other] { $total } repeticiones
}
ui-replay-contribute_nothing_shared = Primero elige qué compartir en Configuración
ui-replay-contribute_none_listed = No hay repeticiones listadas para aportar
ui-replay-contribute_not_ready = Las repeticiones se pueden aportar cuando se carguen los datos del juego y la configuración
ui-replay-contribute_already_running = Ya hay un envío de aportes en curso
ui-replay-auto_export_failed = No se pudo exportar una batalla: { $error }
ui-replay-auto_exported = Se exportó la batalla a { $file }
ui-replay-opened_new_battle = Se abrió la nueva batalla: { $battle }
ui-replay-new_battle_listed = Nueva batalla: { $battle }
ui-replay-results_arrived = Llegaron los resultados de la batalla { $battle }
ui-replay-constants_written = { $count ->
    [one] Se descargó el mapeo de resultados para { $count } build
   *[other] Se descargaron los mapeos de resultados para { $count } builds
}
ui-replay-constants_import_title = Importar un constants.json
ui-replay-constants_imported = Se importó el mapeo de resultados para la build { $build }
ui-replay-constants_import_failed = No se importó ese mapeo: { $reason }
ui-replay-constants_no_build = Primero carga una build del juego
ui-replay-constants_latest_written = Se descargó el mapeo de resultados más reciente
ui-replay-constants_check_failed = No se pudieron comprobar los mapeos de resultados: { $reason }
ui-replay-constants_build_label = build { $build }
ui-replay-constants_generating = Actualizando las constantes del juego para { $version }...
ui-replay-constants_generated = Las constantes del juego para { $version } se generaron en { $seconds } s
ui-replay-constants_generation_failed = No se pudieron actualizar las constantes del juego para { $version }: { $reason }. { $fallback }
ui-replay-constants_fallback_kept = Se conservan las constantes ya guardadas para esta versión.
ui-replay-constants_fallback_published = Se usan las constantes publicadas para la build { $build }.
ui-replay-constants_fallback_embedded = Se usan las constantes integradas.
ui-replay-copy_latest_log = Copiar el último registro al portapapeles
ui-replay-load_alt_perspective = Cargar la perspectiva del otro equipo...
ui-replay-load_alt_perspective_failed = Error al combinar la repetición: { $error }
ui-replay-not_enough_memory = No hay suficiente memoria para cargar los datos del juego de esta repetición: se necesitan { $needed } y hay { $available } disponibles. Cierra otros programas y vuelve a abrir la repetición.
ui-replay-load_alt_perspective_limit = Esta batalla ya se está leyendo a través de { $limit ->
    [one] { $limit } grabación más
   *[other] { $limit } grabaciones más
}
ui-replay-consumable_charges_remaining = { $remaining } restantes de { $total ->
    [one] { $total } carga
   *[other] { $total } cargas
}
ui-replay-consumable_charges_unlimited = { $used } usadas (cargas ilimitadas)
ui-replay-consumable_header_remaining = Restantes
ui-replay-consumable_header_total = Total
ui-replay-consumable_charges_infinite = ∞
ui-replay-consumable_sent_to = { $count ->
    [1] Enviado a { $ship } ({ $player })
   *[other] Enviado a { $ship } ({ $player }) x{ $count }
}
ui-replay-consumable_received_from = { $count ->
    [1] { $consumable } de { $ship } ({ $player })
   *[other] { $consumable } de { $ship } ({ $player }) x{ $count }
}
ui-replay-sections-supports_received = Consumibles de apoyo recibidos ({ $total }):
ui-replay-autoload_latest = Cargar automáticamente la última repetición
ui-replay-autoload_latest_tooltip = Abrir una partida en cuanto el juego termine de escribirla
ui-replay-anonymize_names = Anonimizar nombres de jugadores
ui-replay-anonymize_names_tooltip = Mostrar nombres generados en lugar de los nombres de jugadores y las etiquetas de clan. Las exportaciones conservan los nombres reales.
ui-replay-hide_test_ship_stats = Ocultar estadísticas de barcos de prueba
ui-replay-hide_test_ship_stats_tooltip = Mostrar NDA en lugar del daño, las bajas y las calificaciones en batallas jugadas con un barco de prueba.
ui-replay-show_without_game_data = Mostrar repeticiones sin datos del juego
ui-replay-show_without_game_data_tooltip = Listar repeticiones de versiones del juego que no están instaladas ni en la caché de datos del juego. No se pueden abrir hasta que se descarguen los datos del juego de esa versión.
ui-replay-group_win_rate_all_modes = Contar todos los modos de juego en el % de victorias de los grupos
ui-replay-group_win_rate_all_modes_tooltip = De forma predeterminada, los encabezados de grupo solo cuentan batallas aleatorias y clasificatorias. Al activarlo se cuentan todos los modos de juego y el % de victorias no se colorea, ya que los colores están calibrados para batallas aleatorias.
ui-replay-select_replay = Selecciona una repetición
ui-replay-drop_hint = Suelta aquí una repetición para abrirla, o una carpeta para listar sus repeticiones
ui-replay-scanning = Analizando repeticiones...
ui-replay-scanning_count = Leyendo repetición { $done } de { $total }
ui-replay-no_replays_in = No hay repeticiones en { $folder }
ui-replay-listing_failed = No se pudieron listar las repeticiones de aquí: { $reason }
ui-replay-drop_folder_hint = Suelta una carpeta en la ventana para listarla en su propia pestaña
ui-replay-new_tag = Nueva
ui-replay-loading_game_data = Cargando datos del juego...
ui-replay-game_data_failed = Error al cargar los datos del juego: { $error }
ui-replay-group_label = Agrupación de repeticiones
ui-replay-column_filters = Filtros de columna
ui-replay-row_elements = Elementos de fila
ui-replay-row_element_personal_rating = Rating personal
ui-replay-row_element_match_contribution = Contribución a la partida
ui-replay-row_element_division = División
ui-replay-row_element_twitch = Chat de Twitch
ui-replay-row_element_damage = Daño
ui-replay-row_element_kills = Eliminaciones
ui-replay-row_element_time = Hora de la batalla
ui-replay-listing_options = Opciones de listado
ui-replay-open = Abrir
ui-replay-open_file = Abrir archivo de repetición...
ui-replay-check_game_data = Comprobar datos del juego
ui-replay-check_game_data_tooltip = Comprobar los datos del juego que necesitan las repeticiones de este directorio
ui-replay-close_side_panel = Cerrar panel
ui-replay-nda = NDA
ui-replay-chat = Chat
ui-replay-game_chat = Chat del juego
ui-replay-save_to_file = Guardar en archivo
ui-replay-chat_copied = Chat copiado
ui-replay-copy_message = Copiar mensaje
ui-replay-actions = Acciones
ui-replay-row_actions_hint = Acciones del jugador (o haz clic derecho en la fila)
ui-replay-section_match = Partida
ui-replay-section_export = Exportar
ui-replay-section_debug = Depuración
ui-replay-timeline = Línea de tiempo de la partida
ui-replay-row_not_indexed = sin indexar
ui-replay-hover_survived = Sobrevivió
ui-replay-hover_sunk = Hundido
ui-replay-hover_not_indexed = Sin indexar
ui-replay-row_kills = { $count ->
    [one] { $count } eliminación
   *[other] { $count } eliminaciones
}
ui-replay-row_survived = vivo
ui-replay-row_sunk = hundido
ui-replay-row_division = División: { $members }
ui-replay-export_results_json = Resultados: JSON
ui-replay-export_results_cbor = Resultados: CBOR
ui-replay-export_results_csv = Resultados: CSV
ui-replay-timeline_filter_all = Todos
ui-replay-timeline_filter_none = Ninguno
ui-replay-timeline_search_hint = Buscar barco o jugador
ui-replay-timeline_no_events = No se detectaron eventos significativos.
ui-replay-timeline_no_matches = Ningún evento coincide con el filtro actual.
ui-replay-timeline_parsing = Analizando eventos...
ui-replay-timeline_failed = Error al extraer la línea de tiempo de la partida: { $error }
ui-replay-timeline_retry = Reintentar
ui-replay-timeline_export_tooltip = Se aplica a los eventos visibles después de filtrar.
ui-replay-timeline_copied = Línea de tiempo copiada
ui-replay-timeline_event_copied = Evento copiado
ui-replay-timeline_saved = Cronología guardada en { $path }
ui-replay-timeline_save_failed = No se guardó la cronología: { $error }
ui-replay-timeline_kind_health_lost = Daño intenso
ui-replay-timeline_kind_death = Destruido
ui-replay-timeline_kind_cap_contested = Punto en disputa
ui-replay-timeline_kind_cap_flipped = Punto capturado
ui-replay-timeline_kind_cap_being_captured = Punto en captura
ui-replay-timeline_kind_radar = Radar usado
ui-replay-timeline_kind_support_consumable = Consumible de apoyo
ui-replay-timeline_kind_advantage = Cambio de ventaja
ui-replay-timeline_kind_disconnected = Desconectado

## ui.replay.context
ui-replay-context-open_in_new_tab = Abrir en nueva pestaña
ui-replay-context-copy_cell = Copiar celda
ui-replay-context-copy_row = Copiar fila
ui-replay-context-copy_table = Copiar tabla
ui-replay-context-copy_row_markdown = Copiar fila como Markdown
ui-replay-context-copy_table_markdown = Copiar tabla como Markdown
ui-replay-context-pin_column = Fijar columna
ui-replay-context-unpin_column = Desfijar columna
ui-replay-context-copied = Copiado
ui-replay-context-copy_path = Copiar ruta
ui-replay-context-copy_replays = { $count ->
    [one] Copiar repetición
   *[other] Copiar { $count } repeticiones
}
ui-replay-context-copy_paths = { $count ->
    [one] Copiar ruta
   *[other] Copiar { $count } rutas
}
ui-replay-context-show_in_explorer = Mostrar en el explorador de archivos
ui-replay-context-show_replay_controls = Mostrar controles de repetición
ui-replay-context-open_in_game = Abrir en el juego
ui-replay-open_in_game-game_running = Cierra el juego para ver una repetición.
ui-replay-context-render_replay = Renderizar repetición
ui-replay-render = { ui-replay-context-render_replay }
ui-replay-context-set_session_stats = { $count ->
    [one] Establecer como estadísticas de sesión ({ $count } repetición)
   *[other] Establecer como estadísticas de sesión ({ $count } repeticiones)
}
ui-replay-context-add_session_stats = { $count ->
    [one] Agregar a estadísticas de sesión ({ $count } repetición)
   *[other] Agregar a estadísticas de sesión ({ $count } repeticiones)
}
ui-replay-context-render_to_video = { $count ->
    [one] Exportar como video
   *[other] Exportar { $count } repeticiones como video
}
ui-replay-context-render_to_clipboard = { $count ->
    [one] Exportar al portapapeles
   *[other] Exportar { $count } repeticiones al portapapeles
}
ui-replay-context-generate_stats_card = { $count ->
    [one] Generar tarjeta de estadísticas
   *[other] Generar tarjeta de estadísticas ({ $count } repeticiones)
}
ui-replay-context-share_on_shipbuilds = Compartir repetición en ShipBuilds

## ui.replay.share
ui-replay-share-description = La repetición se sube a ShipBuilds.com y se renderiza para que cualquiera con el enlace pueda verla. La anonimización reemplaza los nombres de jugadores y las etiquetas de clan, pero no el texto de los mensajes del chat.
ui-replay-share-anonymize = Anonimizar nombres de jugadores
ui-replay-share-share = Compartir
ui-replay-share-uploading = Subiendo la repetición a ShipBuilds...
ui-replay-share-link_copied = Enlace para compartir copiado: { $url }
ui-replay-share-render_failed = ShipBuilds no pudo renderizar esta repetición. Puede que su versión del juego aún no sea compatible.
ui-replay-share-open = Abrir
ui-replay-share-too_large = La repetición supera los 10 MiB que acepta ShipBuilds.
ui-replay-share-unreadable = ShipBuilds no pudo leer la repetición: { $reason }
ui-replay-share-rate_limited = ShipBuilds limita la frecuencia con la que se pueden compartir repeticiones. Vuelve a intentarlo en unos minutos.
ui-replay-share-queue_full = La cola de renderizado de ShipBuilds está llena. Vuelve a intentarlo en { $seconds } segundos.
ui-replay-share-queue_full_later = La cola de renderizado de ShipBuilds está llena. Vuelve a intentarlo en breve.
ui-replay-share-failed = No se pudo compartir la repetición: { $error }

## ui.replay.column
ui-replay-column-visibility = Columnas visibles
ui-replay-column-reset_visibility = Restablecer columnas predeterminadas
ui-replay-column-none_visible = No hay columnas de jugador visibles.
ui-replay-column-player_name = Nombre del jugador
ui-replay-column-base_xp = XP base
ui-replay-column-ship_name = Nombre del barco
ui-replay-column-hits = Impactos
ui-replay-column-heals = Curaciones
ui-replay-column-heals_tooltip = Cantidad de activaciones del Equipo de reparación observadas para este jugador. Puede ser inexacta para barcos que no se renderizaron en pantalla (es decir, barcos enemigos que nunca fueron avistados).
ui-replay-column-heals_no_repair_tooltip = Este barco no tiene el consumible Equipo de reparación.
ui-replay-column-kills = Eliminaciones
ui-replay-column-observed_damage = Daño observado
ui-replay-column-actual_damage = Daño real
ui-replay-column-potential_damage = Daño potencial
ui-replay-column-time_lived = Tiempo de vida
ui-replay-column-fires = Incendios
ui-replay-column-floods = Inundaciones
ui-replay-column-citadels = Ciudadelas
ui-replay-column-crits = Críticos
ui-replay-column-received_damage = Daño recibido
ui-replay-column-distance_traveled = Distancia recorrida
ui-replay-column-skills = Habilidades
ui-replay-column-personal_rating = PR
ui-replay-column-match_contribution = CP

## ui.rating
ui-rating-personal_rating = Rating personal
ui-rating-match_contribution = Contribución a la partida
ui-rating-versus_average = vs. promedio
ui-rating-damage = Daño
ui-rating-kills = Destrucciones
ui-rating-wins = Victoria
ui-rating-team_damage_share = Parte del daño del equipo
ui-rating-tanking = Fuego atraído
ui-rating-spotting = Detección
ui-rating-objectives = Objetivos
ui-rating-anti_air = Antiaéreo
ui-rating-torpedo_warnings = Avisos de torpedos
ui-rating-critical_bursts = Ráfagas críticas
ui-rating-unrated_early_exit = Sin CP: la grabación terminó antes que la batalla
ui-rating-mc_unrated_battle_type = Sin CP: la contribución a la partida solo aplica a batallas aleatorias y clasificatorias

## ui.rating.detail
ui-rating-detail-versus_expected = { $actual } vs. { $expected } esperado
ui-rating-detail-wins = { $actual } ganadas vs. { $expected } esperadas
ui-rating-detail-weighted_damage = { $actual } vs. { $expected } esperado, daño a destructores y submarinos x1.2
ui-rating-detail-team_damage_share = { $share }% del daño del equipo a enemigos, { $even }% es una parte equitativa
ui-rating-detail-tanking = { $potential } de daño potencial, { $class }x el promedio de la clase, { $team }x una parte equitativa del equipo
ui-rating-detail-spotting = { $damage } de daño por detección (promedio de la clase { $baseline }), { $ships } de PS de barcos detectados (promedio { $ships_baseline })
ui-rating-detail-objectives = Puntos: { $capture } por capturar, { $block } por bloquear, { $reset } por reiniciar, { $battle_end } mantenidos al final, { $hold } por mantener (contados a un cuarto)
ui-rating-detail-anti_air_planes = { $strike ->
    [one] { $strike } avión de ataque
   *[other] { $strike } aviones de ataque
}, { $support ->
    [one] { $support } caza o explorador
   *[other] { $support } cazas y exploradores
}
ui-rating-detail-anti_air_damage = { $damage } de daño AA
ui-rating-detail-torpedo_warnings = { $threatening ->
    [one] { $threatening } torpedo peligroso detectado
   *[other] { $threatening } torpedos peligrosos detectados
}
ui-rating-detail-critical_bursts = { $count ->
    [one] { $count } ráfaga crítica
   *[other] { $count } ráfagas críticas
}: { $bursts }. Solo visibles para barcos cerca del jugador que grabó
ui-rating-detail-critical_burst = { $share }% de { $ship } en { $seconds } s
ui-rating-detail-critical_burst_at_once = { $share }% de { $ship } de una vez

## ui.personal_rating
ui-personal_rating-unrated_hover = El rating personal solo se aplica a batallas aleatorias y clasificatorias.

## ui.rating.basis
ui-rating-basis-static = Estático
ui-rating-basis-dynamic = Dinámico
ui-rating-basis-static_explained = Estático: medido contra una constante fija o una referencia de la clase
ui-rating-basis-dynamic_explained = Dinámico: medido contra los valores esperados de wows-numbers o los demás jugadores de esta batalla

## ui.replay.group
ui-replay-group-date = Fecha
ui-replay-group-ship = Barco
ui-replay-group-none = Ninguno

## ui.replay.player
ui-replay-player-hidden_profile = El jugador tiene un perfil oculto
ui-replay-player-never_connected = El jugador nunca se conectó a la partida
ui-replay-player-disconnected_at = Desconexión
ui-replay-player-reconnected_at = Reconexión
ui-replay-player-disconnect_duration = Duración
ui-replay-player-reconnect_unknown = No registrado

## ui.replay.build
ui-replay-build-open_shiptool = Abrir build en ShipTool
ui-replay-build-open_in_ship_builder = Abrir build en WoWs SB
ui-replay-build-copy_link = Copiar enlace del build
ui-replay-build-copy_short_link = Copiar enlace corto del build
ui-replay-build-link_copied = Enlace del build copiado
ui-replay-build-open_wows_numbers = Abrir página de WoWs Numbers
ui-replay-build-not_spotted = Este barco nunca fue avistado. Información del build no disponible.

## ui.replay.sections
ui-replay-sections-achievements = Logros
ui-replay-sections-ribbons = Listones
ui-replay-sections-modules = Módulos:
ui-replay-sections-modules_none = Sin módulos
ui-replay-sections-signals = Señales:
ui-replay-sections-loadout = Equipamiento:
ui-replay-sections-loadout_none = Sin equipamiento
ui-replay-sections-captain_skills = Habilidades del capitán:
ui-replay-sections-captain_skills_none = Sin habilidades del capitán
ui-replay-sections-consumables = Consumibles:
ui-replay-sections-fire_chance = Probabilidad de incendio efectiva
ui-replay-sections-fire_chance_expected = esperado
ui-replay-sections-fire_chance_fires = { $fires ->
    [one] { $fires } incendio
   *[other] { $fires } incendios
}
ui-replay-sections-fire_chance_eligible_hits = { $hits ->
    [one] { $hits } impacto que pudo provocarlo
   *[other] { $hits } impactos que pudieron provocarlo
}
ui-replay-sections-fire_chance_ships = en { $ships ->
    [one] { $ships } barco objetivo
   *[other] { $ships } barcos objetivo
}
ui-replay-sections-fire_chance_expected_fires = esperados { $fires } incendios
ui-replay-sections-fire_chance_per_ship = Por barco objetivo
ui-replay-sections-fire_chance_no_eligible_hits = sin impactos que pudieran provocar un incendio
ui-replay-sections-fire_chance_formula = Fórmula de probabilidad de incendio del atacante
ui-replay-sections-fire_chance_formula_base = burnProb base
ui-replay-sections-fire_chance_formula_clamped = limitado
ui-replay-sections-fire_chance_breakdown = Desglose
ui-replay-sections-fire_chance_shells_fired = { $count ->
    [one] proyectil HE disparado
   *[other] proyectiles HE disparados
}
ui-replay-sections-fire_chance_he_hits = { $count ->
    [one] impacto HE en un barco
   *[other] impactos HE en un barco
}
ui-replay-sections-fire_chance_no_target_ship = { $count ->
    [one] impacto HE no atribuible a un barco objetivo
   *[other] impactos HE no atribuibles a un barco objetivo
}
ui-replay-sections-fire_chance_eligible = pudieron provocar un incendio
ui-replay-sections-fire_chance_ribbons = { $count ->
    [one] listón SetFire
   *[other] listones SetFire
}
ui-replay-sections-fire_chance_ribbons_credited = atribuidos a un proyectil
ui-replay-sections-fire_chance_ribbons_uncredited = sin atribuir
ui-replay-sections-fire_chance_unattributed_no_burn_state = no hay cambio de estado de incendio con el cual emparejarlo
ui-replay-sections-fire_chance_unattributed_already_credited = un incendio anterior ya usó el impacto cercano
ui-replay-sections-fire_chance_unattributed_secondary_contest = una de nuestras propias secundarias pudo haberlo provocado igualmente
ui-replay-sections-fire_chance_unattributed_hit_contest = cada impacto nuestro cercano era ambiguo con otro
ui-replay-sections-fire_chance_unattributed_all_excluded = cada impacto nuestro cercano ya estaba excluido
ui-replay-sections-fire_chance_unattributed_none_could_burn = ningún impacto nuestro cercano pudo provocar un incendio
ui-replay-sections-fire_chance_unattributed_no_hit = ningún impacto nuestro cayó dentro de la ventana
ui-replay-sections-fire_chance_not_applicable = víctima ya destruida, no aplica
ui-replay-sections-fire_chance_copied = Desglose de probabilidad de incendio copiado
ui-replay-sections-fire_chance_click_to_copy = Haz clic para copiar este desglose
ui-replay-sections-fire_chance_exclusion_already_burning = la sección ya estaba en llamas
ui-replay-sections-fire_chance_exclusion_victim_build_unknown = build de la víctima desconocida, las zonas de incendio pueden estar unidas
ui-replay-sections-fire_chance_exclusion_damage_control_active = Equipo de control de daños activo
ui-replay-sections-fire_chance_exclusion_damage_control_unknown = estado del control de daños desconocido
ui-replay-sections-fire_chance_exclusion_observation_gap = hueco de observación
ui-replay-sections-fire_chance_exclusion_consumable_unreliable = modelo de activación de consumibles poco confiable
ui-replay-sections-fire_chance_exclusion_victim_fate_unknown = destino de la víctima desconocido
ui-replay-sections-fire_chance_exclusion_hit_type_does_not_roll = el tipo de impacto no tira por incendio
ui-replay-sections-fire_chance_exclusion_no_geometry = sin geometría de sección de incendio
ui-replay-sections-fire_chance_exclusion_impact_unplaceable = no se pudo ubicar el impacto en el barco con el que se emparejó
ui-replay-sections-fire_chance_exclusion_victim_pose_unknown = posición de la víctima desconocida al momento del impacto
ui-replay-sections-fire_chance_exclusion_ambiguous_hit = ambiguo con otro impacto nuestro
ui-replay-sections-damage_events = Eventos de daño

## ui.replay.debug
ui-replay-debug-view_raw_metadata = Ver metadatos en bruto del jugador
ui-replay-debug-raw_metadata = Metadatos en bruto
ui-replay-debug-raw_results = Resultados sin procesar
ui-replay-debug-mapped_results = Resultados mapeados
ui-replay-debug-player_metadata = Metadatos del jugador
ui-replay-debug-search = Buscar
ui-replay-debug-previous_match = Coincidencia anterior (Shift+Enter)
ui-replay-debug-next_match = Coincidencia siguiente (Enter)

## ui.replay.controls
ui-replay-controls-window_title = Controles de repetición
ui-replay-controls-unavailable = Controles no disponibles (commands.scheme.xml no encontrado en los archivos del juego).

## ui.collab
ui-collab-session = Sesión
ui-collab-starting = Iniciando sesión...
ui-collab-session_active = Sesión activa
ui-collab-connected_to_session = Conectado a la sesión
ui-collab-session_token = Token de sesión:
ui-collab-toggle_visibility = Alternar visibilidad del token
ui-collab-copy_token = Copiar token
ui-collab-token_copied = Token copiado al portapapeles
ui-collab-copy_web_link = Copiar enlace web
ui-collab-web_link_copied = Enlace web copiado al portapapeles
ui-collab-copy_localhost_link = Copiar enlace localhost
ui-collab-localhost_copied = Enlace localhost copiado al portapapeles
ui-collab-connected_count = { $count } conectados
ui-collab-promote_cohost = Promover a coanfitrión
ui-collab-permissions = Permisos
ui-collab-lock_annotations = Bloquear anotaciones
ui-collab-lock_settings = Bloquear configuración
ui-collab-reset_overrides = Restablecer anulaciones del cliente
ui-collab-reset_overrides_tooltip = Restablecer todos los cambios de configuración de visualización del cliente
ui-collab-leave = Salir
ui-collab-role_host = Anfitrión
ui-collab-role_cohost = Coanfitrión
ui-collab-you = (tú)
ui-collab-display_name = Nombre visible:
ui-collab-display_name_hint = Tu nombre...
ui-collab-enter_display_name = Ingresa un nombre visible primero
ui-collab-host_session = Crear una sesión
ui-collab-start_session = Iniciar sesión
ui-collab-join_session = Unirse a una sesión
ui-collab-paste_and_join = Pegar token y unirse
ui-collab-clipboard_empty = El portapapeles está vacío
ui-collab-invalid_token = Token inválido: { $error }
ui-collab-no_runtime = No se pudo iniciar la sesión: no hay entorno de ejecución
ui-collab-shared_windows = Ventanas compartidas
ui-collab-max_boards = Máximo { $count } pizarras tácticas abiertas
ui-collab-watching = Observando
ui-collab-waiting_for_frames = Esperando a que llegue la batalla
ui-collab-open = Abrir
ui-collab-open_for_everyone = Abrir para todos
ui-collab-tactics_board = Pizarra táctica

## battle
battle-victory = VICTORIA
battle-defeat = DERROTA
battle-draw = EMPATE
battle-battle_starts_in = LA BATALLA COMIENZA EN

## finish_type
finish_type-unknown = Batalla finalizada
finish_type-extermination = Todos los barcos enemigos destruidos
finish_type-base_captured = Base capturada
finish_type-timeout = Tiempo agotado
finish_type-failure = Misión fallida
finish_type-technical = Finalización técnica
finish_type-score = Límite de puntuación alcanzado
finish_type-score_on_timeout = Ventaja en puntuación al límite de tiempo
finish_type-pve_success = Misión cumplida
finish_type-pve_failed = Misión fallida
finish_type-score_zero = Puntuación agotada
finish_type-score_excess = Límite de puntuación superado

## death_cause
death_cause-unknown = Desconocida ({ $name })
death_cause-artillery = Batería principal
death_cause-secondaries = Batería secundaria
death_cause-torpedo = Torpedos
death_cause-dive_bomber = Bombas
death_cause-aerial_torpedo = Torpedos aéreos
death_cause-fire = Incendio
death_cause-ramming = Embestida
death_cause-terrain = Terreno
death_cause-flooding = Inundación
death_cause-mirror = Daño a aliados reflejado
death_cause-sea_mine = Mina marina
death_cause-special = Especial
death_cause-depth_charge = Cargas de profundidad
death_cause-aerial_rocket = Cohetes
death_cause-detonation = Detonación
death_cause-health = Puntos de vida agotados
death_cause-ap_shell = Proyectil AP
death_cause-he_shell = Proyectil HE
death_cause-cs_shell = Proyectil SAP
death_cause-fel = Fel
death_cause-portal = Portal
death_cause-skip_bombs = Bombas de rebote
death_cause-sector_wave = Onda de sector
death_cause-acid = Ácido
death_cause-laser = Láser
death_cause-match = Partida
death_cause-timer = Temporizador
death_cause-aerial_depth_charge = Cargas de profundidad aéreas
death_cause-event_1 = Arma de evento 1
death_cause-event_2 = Arma de evento 2
death_cause-event_3 = Arma de evento 3
death_cause-event_4 = Arma de evento 4
death_cause-event_5 = Arma de evento 5
death_cause-event_6 = Arma de evento 6
death_cause-missile = Misil

## ui.replay.kills
ui-replay-kills-destroyed = Barcos destruidos
ui-replay-kills-destroyed_by = Destruido por
ui-replay-kills-destroyed_no_killer = Destruido

## ui.stats
ui-stats-overview = Resumen
ui-stats-sample_notice = Datos de ejemplo, no partidas registradas
ui-stats-div_all = Todas
ui-stats-div_solo = Solo
ui-stats-div_div = Div
ui-stats-filters = Filtros
ui-stats-own_filters = Filtrar este gráfico por separado
ui-stats-own_filters_tooltip = Acota este gráfico sin cambiar lo que muestran los demás paneles
ui-stats-mode_label = Modo:
ui-stats-clear = Borrar
ui-stats-pr = PR:
ui-stats-mc = CP:
ui-stats-best_frags = Mejor: { $ship } ({ $count ->
    [one] { $count } eliminación
   *[other] { $count } eliminaciones
})
ui-stats-max_damage = Daño máx: { $ship } ({ $damage })
ui-stats-total_free_xp = XP libre: { $xp }
ui-stats-total_gross_credits = Créditos obtenidos: { $credits }
ui-stats-total_net_credits = Créditos netos: { $credits }
ui-stats-copy_markdown = Copiar como Markdown
ui-stats-copy_image = Copiar como imagen
ui-stats-copy_image_done = Gráfico copiado al portapapeles
ui-stats-copy_image_failed = No se pudo copiar el gráfico
ui-stats-copy_csv = Copiar como CSV
ui-stats-remove_games_hint = Eliminar todas las partidas de { $ship } (Ctrl+clic para omitir confirmación)
ui-stats-settings = Configuración
ui-stats-options = Opciones
ui-stats-ships = Barcos
ui-stats-filter_ships = Filtrar barcos del gráfico
ui-stats-all_ships = Todos
ui-stats-no_ships = Ninguno
ui-stats-search_ships = Buscar barcos...
ui-stats-no_ship_matches = Ningún barco coincide con esta búsqueda
ui-stats-search_statistics = Buscar estadísticas
ui-stats-no_statistic_matches = Ninguna estadística coincide con esta búsqueda
ui-stats-ship_selection_count = { $selected } de { $total } seleccionados
ui-stats-all_ships_tooltip = Seleccionar todos los barcos coincidentes
ui-stats-no_ships_tooltip = Borrar la selección de barcos coincidentes
ui-stats-limit_to_recent = Limitar a partidas recientes
ui-stats-limit_to_recent_tooltip = El límite se aplica por barco en Barcos y Gráficos, y a todas las partidas en Resumen.
ui-stats-division_label = División:
ui-stats-add_chart = Agregar gráfico
ui-stats-clear_tooltip = Olvidar todas las partidas registradas
ui-stats-clear_failed = No se borró: { $reason }
ui-stats-clear_ship_confirm = Presiona de nuevo para olvidar las partidas de este barco
ui-stats-copy_table = Copiar esta tabla
ui-stats-copied = Copiado al portapapeles
ui-stats-no_games = No hay partidas registradas con los filtros actuales
ui-stats-nothing_to_plot = Nada que graficar con los filtros actuales
ui-stats-column_ship = Barco
ui-stats-column_battles = Batallas
ui-stats-column_win_rate = % de victorias
ui-stats-column_avg_damage = Daño prom.
ui-stats-column_avg_frags = Elim. prom.
ui-stats-frags = { $count ->
    [one] { $count } eliminación
   *[other] { $count } eliminaciones
}
ui-stats-statistic = Estadística
ui-stats-open_directory_stats = Estadísticas del directorio
ui-stats-open_directory_stats_tooltip = Abrir estadísticas de todas las repeticiones de este directorio y sus subdirectorios
ui-stats-directory_stats_unavailable = Los datos del juego aún se están cargando
ui-stats-directory_reading_task = Leyendo repeticiones para las estadísticas del directorio...
ui-stats-directory_walking = Buscando repeticiones...
ui-stats-directory_scanning = Comprobando { $done } de { $total ->
    [one] { $total } repetición...
   *[other] { $total } repeticiones...
}
ui-stats-directory_reading = Leyendo { $done } de { $total ->
    [one] { $total } repetición...
   *[other] { $total } repeticiones...
}
ui-stats-directory_reload = Recargar
ui-stats-directory_reload_tooltip = Volver a leer las repeticiones de este directorio
ui-stats-open_search_stats_tooltip = Abrir estadísticas de todas las repeticiones que coinciden con esta consulta
ui-stats-search_reading_task = Leyendo repeticiones para las estadísticas de la búsqueda...
ui-stats-search_reload_tooltip = Volver a ejecutar la consulta y leer las repeticiones que coinciden
ui-stats-search_all_replays = Todas las repeticiones
ui-stats-directory_skipped = { $count ->
    [one] { $count } repetición omitida
   *[other] { $count } repeticiones omitidas
}
ui-stats-directory_skipped_detail =
    Ilegibles: { $unreadable }
    Sin datos del juego para su build: { $missing_build }
    Sin resultados de batalla: { $no_results }
ui-stats-chart = Gráfico
ui-stats-combine_ships = Combinar barcos
ui-stats-running_average = Promedio acumulado
ui-stats-value_labels = Etiquetas de valores
ui-stats-reset_view = Restablecer vista
ui-stats-keep_current_layout = Mantener diseño actual
ui-stats-session_title = Estadísticas de sesión
ui-stats-session_manual = Manual
ui-stats-session_since_opened = Desde que se abrió la aplicación
ui-stats-session_manual_tooltip = La sesión contiene las batallas que juegas y las repeticiones que estableces o agregas desde la lista de repeticiones. Se conserva entre ejecuciones.
ui-stats-session_since_opened_tooltip = La sesión contiene cada batalla que comenzó a las { $time } o después, cuando se abrió la aplicación. Tu sesión manual se conserva y vuelve cuando cambias a Manual.
ui-stats-session_battles = { $count ->
    [one] { $count } batalla
   *[other] { $count } batallas
}
ui-stats-session_chip_manual = Sesión: { $battles }
ui-stats-session_chip_since = Sesión desde { $time }: { $battles }
ui-stats-session_empty_title = Aún no hay batallas en esta sesión
ui-stats-session_empty_manual = Las batallas que juegas se unen a la sesión al terminar. También puedes establecer o agregar repeticiones desde el menú de la lista de repeticiones.
ui-stats-session_empty_since = Las batallas que comiencen después de las { $time } se unen a la sesión al terminar.
ui-stats-session_set_add_unavailable = La sesión contiene batallas desde las { $time }. Cambia a Manual para establecer o agregar repeticiones.
ui-stats-clear_unavailable_since = Una sesión desde que se abrió la aplicación no se guarda. Cambia a Manual para borrar la sesión guardada.
ui-stats-charts_save_failed = No se guardó la configuración de las gráficas: { $reason }
ui-stats-layout_save_failed = No se guardó el diseño de las gráficas: { $reason }
ui-stats-axis_game = Partida
ui-stats-chart_hover_game = Partida { $number }, { $time }
ui-stats-series_average = { $stat } (promedio)
ui-stats-series_running = { $stat } (acumulado)
ui-stats-series_more = +{ $count } más
ui-stats-mode_random = Aleatorias
ui-stats-mode_ranked = Clasificatorias
ui-stats-mode_other = Otras
ui-stats-win_rate_rated_only = El % de victorias solo cuenta batallas aleatorias y clasificatorias
ui-stats-win_rate_breakdown_line = { $mode }: { $rate } (batallas: { $battles })
ui-stats-matches = Partidas
ui-stats-column_time = Hora
ui-stats-column_mode = Modo
ui-stats-column_result = Resultado
ui-stats-keep_game = Contar esta partida en las estadísticas
ui-stats-leave_out_game = Excluir esta partida de las estadísticas
ui-stats-leave_out_ship = Excluir todas las partidas con { $ship }
ui-stats-leave_out_ship_hint = Excluir { $ship } de las estadísticas
ui-stats-keep_all_games = Contar todas las partidas
ui-stats-keep_all_games_tooltip = Volver a contar todas las partidas excluidas manualmente
ui-stats-left_out_only = Solo excluidas
ui-stats-match_count = { $shown } de { $total ->
    [one] { $total } partida
   *[other] { $total } partidas
}, { $left_out ->
    [one] { $left_out } excluida
   *[other] { $left_out } excluidas
}
ui-stats-no_matches = Ninguna partida coincide con los filtros actuales
ui-stats-search_matches = Buscar por barco...
ui-stats-ship_filter_tooltip = Elige qué barcos cuentan en las estadísticas
ui-stats-keep_ships_tooltip = Contar todos los barcos coincidentes
ui-stats-leave_out_ships_tooltip = Excluir todos los barcos coincidentes de las estadísticas
ui-stats-dates = Fechas
ui-stats-all_dates = Todas las fechas
ui-stats-clear_dates = Mostrar todas las fechas
ui-stats-games_left_out = { $count ->
    [one] { $count } partida excluida
   *[other] { $count } partidas excluidas
}
ui-stats-reset_filters = Restablecer filtros
ui-stats-reset_filters_tooltip = Mostrar todas las partidas: sin límite, rango de fechas, división, modo ni barcos y partidas excluidos

## ui.stats.card
ui-stats-card-no_selection = Primero selecciona en la lista de repeticiones las repeticiones para la tarjeta.
ui-stats-card-no_game_data = Las repeticiones no se pueden leer hasta que se carguen los datos del juego.
ui-stats-card-reading = Leyendo batallas para la tarjeta de estadísticas: { $done } de { $total }
ui-stats-card-read_failed = No se pudieron leer las batallas para la tarjeta de estadísticas: { $reason }
ui-stats-card-dialog_title = Tarjeta de estadísticas
ui-stats-card-title_label = Título
ui-stats-card-copy = Copiar como imagen
ui-stats-card-copy_section = Copiar esta sección como imagen
ui-stats-card-copied = Tarjeta de estadísticas copiada al portapapeles
ui-stats-card-copy_failed = No se pudo copiar la tarjeta de estadísticas: { $reason }
ui-stats-card-save = Guardar como PNG
ui-stats-card-save_title = Guardar tarjeta de estadísticas
ui-stats-card-saved = Tarjeta de estadísticas guardada en { $path }
ui-stats-card-save_failed = No se pudo guardar la tarjeta de estadísticas: { $reason }
ui-stats-card-close = Cerrar
ui-stats-card-nothing_shown = Activa una sección para mostrarla aquí.
ui-stats-card-battles = Batallas
ui-stats-card-default_title = { $kind } { $dates }
ui-stats-card-date_range = { $first } - { $last }
ui-stats-card-battle_count = { $count ->
    [one] { $count } batalla
   *[other] { $count } batallas
}
ui-stats-card-section-overview = Resumen
ui-stats-card-section-endings = Cómo terminaron las batallas
ui-stats-card-section-lengths = Duración de las batallas
ui-stats-card-section-players = Jugadores
ui-stats-card-section-trades = Intercambio de PV
ui-stats-card-section-ships = Por barco
ui-stats-card-section-tiers = Por nivel
ui-stats-card-section-classes = Por clase
ui-stats-card-section-nations = Por nación
ui-stats-card-section-maps = Por mapa
ui-stats-card-section-opponents = Clanes rivales
ui-stats-card-section-battles = Batallas
ui-stats-card-total_battles = Batallas
ui-stats-card-wins_label = Victorias
ui-stats-card-losses_label = Derrotas
ui-stats-card-draws_label = Empates
ui-stats-card-count_share = { $count } ({ $share })
ui-stats-card-avg_damage = Daño prom.
ui-stats-card-avg_frags = Bajas prom.
ui-stats-card-avg_base_xp = XP base prom.
ui-stats-card-avg_spotting = Daño por avistamiento prom.
ui-stats-card-avg_potential = Daño potencial prom.
ui-stats-card-survival_rate = Supervivencia
ui-stats-card-stomps = Palizas dadas
ui-stats-card-stomps_hint = Victorias terminadas en { $minutes } minutos o menos desde el inicio de la batalla.
ui-stats-card-stomped = Palizas recibidas
ui-stats-card-stomped_hint = Derrotas terminadas en { $minutes } minutos o menos desde el inicio de la batalla.
ui-stats-card-close_wins = Victorias ajustadas
ui-stats-card-close_losses = Derrotas ajustadas
ui-stats-card-close_hint = Decididas por el límite de puntos o el tiempo con { $points } puntos o menos de diferencia entre los equipos, o decididas de otra forma con { $seconds } segundos o menos en el reloj.
ui-stats-card-ending-elimination = Un equipo eliminado
ui-stats-card-ending-points_limit = Se alcanzó el límite de puntos
ui-stats-card-ending-timeout = Ventaja de puntos al acabar el tiempo
ui-stats-card-ending-points_depleted = Se agotaron los puntos
ui-stats-card-ending-base_captured = Base capturada
ui-stats-card-ending-other = Otro
ui-stats-card-ending-unknown = Desconocido
ui-stats-card-length_min = Más corta
ui-stats-card-length_median = Mediana
ui-stats-card-length_mode = Más común
ui-stats-card-length_mode_value = { $minute }-{ $next } min
ui-stats-card-length_mode_hint = { $count ->
    [one] { $count } batalla terminó en este minuto.
   *[other] { $count } batallas terminaron en este minuto.
}
ui-stats-card-length_max = Más larga
ui-stats-card-tier = Nivel { $tier }
ui-stats-card-hp_ratio = { $ratio }x
ui-stats-card-column-ending = Final
ui-stats-card-column-wins = Victorias
ui-stats-card-column-share_of_wins = De victorias
ui-stats-card-column-losses = Derrotas
ui-stats-card-column-share_of_losses = De derrotas
ui-stats-card-column-player = Jugador
ui-stats-card-column-battles = Batallas
ui-stats-card-column-recorded = Grabadas
ui-stats-card-column-avg_damage = Daño prom.
ui-stats-card-column-avg_spotting = Avistamiento prom.
ui-stats-card-column-avg_potential = Potencial prom.
ui-stats-card-column-hp_dealt = Infligido / PV propios
ui-stats-card-column-hp_received = Recibido / PV propios
ui-stats-card-column-enemies_damaged = Enemigos dañados
ui-stats-card-column-target_classes = Daño por clase de objetivo
ui-stats-card-column-clan = Clan
ui-stats-card-column-result = Resultado
ui-stats-card-column-map = Mapa
ui-stats-card-column-ship = Barco
ui-stats-card-column-tier = Nivel
ui-stats-card-column-class = Clase
ui-stats-card-column-nation = Nación
ui-stats-card-column-length = Duración
ui-stats-card-column-damage = Daño
ui-stats-card-column-win_rate = Tasa de victorias
ui-stats-card-result_win = V
ui-stats-card-result_loss = D
ui-stats-card-result_draw = E
ui-stats-card-result_unknown = ?
ui-stats-card-class_short-carrier = CV
ui-stats-card-class_short-battleship = BB
ui-stats-card-class_short-cruiser = CA
ui-stats-card-class_short-destroyer = DD
ui-stats-card-class_short-submarine = SS
ui-stats-card-more_rows = +{ $count } más
ui-stats-card-note_unreported = { $count ->
    [one] { $count } batalla es de una versión sin resultados de batalla; su daño, bajas, avistamiento y XP no se cuentan.
   *[other] { $count } batallas son de una versión sin resultados de batalla; su daño, bajas, avistamiento y XP no se cuentan.
}
ui-stats-card-note_undecided = { $count ->
    [one] { $count } batalla no tiene resultado registrado.
   *[other] { $count } batallas no tienen resultado registrado.
}
ui-stats-card-note_no_results = { $count ->
    [one] { $count } repetición no tiene resultados de batalla (salida anticipada o sin terminar) y no se cuenta.
   *[other] { $count } repeticiones no tienen resultados de batalla (salida anticipada o sin terminar) y no se cuentan.
}
ui-stats-card-note_missing_build = { $count ->
    [one] { $count } repetición es de una versión del juego sin datos del juego aquí y no se cuenta.
   *[other] { $count } repeticiones son de versiones del juego sin datos del juego aquí y no se cuentan.
}
ui-stats-card-note_unreadable = { $count ->
    [one] { $count } repetición no se pudo leer y no se cuenta.
   *[other] { $count } repeticiones no se pudieron leer y no se cuentan.
}
ui-stats-card-note_merged = { $count ->
    [one] Se combinó { $count } grabación adicional de una batalla listada.
   *[other] Se combinaron { $count } grabaciones adicionales de batallas listadas.
}
ui-stats-card-note_unmeasured = { $count ->
    [one] { $count } batalla no tiene duración registrada.
   *[other] { $count } batallas no tienen duración registrada.
}
ui-stats-card-note_players = Cada jugador que grabó una batalla y sus compañeros de clan en el mismo equipo. Grabadas cuenta las batallas que grabó cada jugador.
ui-stats-card-note_not_reported = Un guion marca una cifra que los resultados de batalla no reportaron.
ui-stats-card-note_trades = Daño infligido y recibido como múltiplos de los PV iniciales del propio jugador, según los resultados de batalla.
ui-stats-card-note_no_targets = Faltó el daño por objetivo en los resultados de { $count } de { $total } batallas de jugadores.
ui-stats-card-note_unnamed_opponents = { $count ->
    [one] { $count } batalla no tuvo un único clan rival.
   *[other] { $count } batallas no tuvieron un único clan rival.
}

## ui.stats.table
ui-stats-table-min = Mín
ui-stats-table-max = Máx
ui-stats-table-total = Total
ui-stats-table-average = Promedio
ui-stats-chart_line = Línea
ui-stats-chart_bar = Barras

## ui.player_tracker
ui-player_tracker-populate_from_replays = Llenar datos desde repeticiones
ui-player_tracker-find_matches = Buscar partidas
ui-player_tracker-open_wows_numbers = Abrir en wows-numbers
ui-player_tracker-open_shipbuilds = Abrir builds en shipbuilds
ui-player_tracker-subtab_players = Jugadores
ui-player_tracker-filter_hint = Filtrar por jugador o clan...
ui-player_tracker-time_period = Periodo
ui-player_tracker-allies = Aliados
ui-player_tracker-enemies = Enemigos
ui-player_tracker-live_no_directory = Configura el directorio de World of Warships para detectar batallas
ui-player_tracker-live_checking = Buscando una batalla en curso...
ui-player_tracker-live_none = No hay ninguna batalla en curso
ui-player_tracker-live_loading_build = Cargando los datos de barcos de esta build; los nombres y clases aparecerán cuando termine.
ui-player_tracker-live_build_load_failed = No se pudieron cargar los datos del juego de esta batalla: { $reason }
ui-player_tracker-session_matches = Partidas de la sesión
ui-player_tracker-session_match_none = Elige una partida de la sesión
ui-player_tracker-session_match_ship = { $time } - { $ship }
ui-player_tracker-session_match_latest = Última partida - { $match_label }
ui-player_tracker-session_matches_hint = Las partidas se conservan hasta que cierras la aplicación.
ui-player_tracker-waiting_for_index = Esperando el índice de repeticiones
ui-player_tracker-loading_clans = Cargando clanes...
ui-player_tracker-loading_players = Cargando jugadores...
ui-player_tracker-index_failed = No se pudo leer el índice: { $reason }
ui-player_tracker-no_players = No hay jugadores indexados en este periodo
ui-player_tracker-note_not_saved = No se guardó: { $reason }
ui-player_tracker-subtab_current_match = Partida actual
ui-player_tracker-encounters_hover = Visto { $total ->
    [one] { $total } vez
   *[other] { $total } veces
} en total, { $range } en el rango de tiempo seleccionado. Visto por última vez { $last }.
ui-player_tracker-never_encountered = No visto antes
ui-player_tracker-copy_wg_id = Haz clic para copiar el WG ID
ui-player_tracker-copied_wg_id = WG ID { $id } copiado
ui-player_tracker-aliases_hover = También conocido como: { $names }
ui-player_tracker-notes_hint = Notas sobre este jugador
ui-player_tracker-nickname_hint = Apodo que se muestra en lugar del nombre en el juego
ui-player_tracker-real_name_hover = Nombre en el juego: { $name }
ui-player_tracker-annotation_title = Apodo y nota para { $name }
ui-player_tracker-set_nickname = Establecer apodo...
ui-player_tracker-change_nickname = Cambiar apodo...
ui-player_tracker-clear_nickname = Borrar apodo
ui-player_tracker-add_note = Agregar nota...
ui-player_tracker-edit_note = Editar nota...
ui-player_tracker-save_annotation = Guardar
ui-player_tracker-arena_count = { $count ->
    [one] { $count } partida registrada
   *[other] { $count } partidas registradas
}
ui-player_tracker-last_encountered_exact = Último encuentro { $timestamp }
ui-player_tracker-subtab_clans = Clanes
ui-player_tracker-clan_no_data = Aún no hay encuentros con clanes registrados.
ui-player_tracker-find_clan_matches = Busca partidas que mencionen esta etiqueta. El índice no tiene un campo exclusivo de clan, así que también coinciden los nombres de jugador que contienen la etiqueta.
ui-player_tracker-clan_sightings_hover = { $range } de estos caen en el rango de tiempo seleccionado.
ui-player_tracker-clan_member_matches = visto en { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
}
ui-player_tracker-show_division_mates = Mostrar compañeros de división
ui-player_tracker-show_division_mates_hover = Cuenta las partidas que jugaste en división. Desactivado por defecto, ya que a esos jugadores los encontraste ahí porque tú los invitaste. Las demás partidas contra los mismos jugadores siempre se cuentan.
ui-player_tracker-seen_in_twitch_chat = Visto en el chat de Twitch
ui-player_tracker-seen_in_twitch_chat_hover = Muestra solo a los jugadores cuyo nombre coincidió con un usuario del chat de Twitch durante una partida contigo.
ui-player_tracker-twitch_seen_hover = Visto en el chat de Twitch como { $logins } en { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
} contigo
ui-player_tracker-win_rate_overall = General
ui-player_tracker-win_rate_ship = Barco
ui-player_tracker-view_compact = Compacta
ui-player_tracker-view_detailed = Detallada
ui-player_tracker-ship_stats = Estadísticas del barco
ui-player_tracker-stats_mode_random = Estadísticas de batallas aleatorias
ui-player_tracker-stats_mode_random_hover = Las tasas de victorias, batallas, daño y cifras de barcos provienen de las batallas aleatorias de los jugadores, no de batallas de este tipo.
ui-player_tracker-stats_resolving = Leyendo la lista de la partida...
ui-player_tracker-roster_unavailable = No se pudo leer la lista de la partida desde la repetición
ui-player_tracker-stats_fetching = Obteniendo estadísticas de los jugadores...
ui-player_tracker-stats_unavailable = Estadísticas no disponibles: { $reason }
ui-player_tracker-stats_rate_limited = Límite de solicitudes alcanzado, se reintentará en { $minutes } min
ui-player_tracker-stats_hidden = El perfil de este jugador es privado
ui-player_tracker-stats_no_data = No hay estadísticas para este jugador
ui-player_tracker-stats_unplayed_ship = No hay batallas registradas en este barco
ui-player_tracker-pr_overall_hover = PR de la cuenta en todos los barcos
ui-player_tracker-pr_ship_hover = PR en este barco
ui-player_tracker-win_rate_hover_line = { $label }: { $rate } en { $count ->
    [one] { $battles } batalla
   *[other] { $battles } batallas
}
ui-player_tracker-win_rate_hover_line_damage = { $label }: { $rate } en { $count ->
    [one] { $battles } batalla
   *[other] { $battles } batallas
}, { $damage } de daño promedio
ui-player_tracker-team_average_win_rate = WR prom.: { $rate }
ui-player_tracker-team_players = { $count ->
    [one] { $count } jugador
   *[other] { $count } jugadores
}
ui-player_tracker-debug_replay_picker = Depuración: tratar una repetición como la partida actual
ui-player_tracker-debug_replay_picker_hover = Carga la lista de jugadores de una repetición terminada en esta pestaña para poder probar el flujo de estadísticas fuera de una batalla.
ui-player_tracker-debug_replay_none = Elige una repetición

## ui.player_tracker.column
ui-player_tracker-column-win_rate = WR
ui-player_tracker-column-personal_rating = PR
ui-player_tracker-column-battles = Batallas
ui-player_tracker-column-avg_damage = Daño
ui-player_tracker-column-encounters = Visto
ui-player_tracker-column-clan = Clan
ui-player_tracker-column-player_name = Nombre del jugador
ui-player_tracker-column-total_encounters = Encuentros totales
ui-player_tracker-column-encounters_in_range = Encuentros en rango de tiempo
ui-player_tracker-column-last_encountered = Último encuentro
ui-player_tracker-column-members = Miembros
ui-player_tracker-column-matches = Partidas
ui-player_tracker-column-sightings = Avistamientos

## ui.player_tracker.period
ui-player_tracker-period-past_hour = Última hora
ui-player_tracker-period-past_six_hours = Últimas 6 horas
ui-player_tracker-period-past_day = Últimas 24 horas
ui-player_tracker-period-past_week = Última semana
ui-player_tracker-period-past_month = Último mes
ui-player_tracker-period-all_time = Todo el tiempo

## ui.twitch
ui-twitch-possible_name = Posible nombre de stream: { $name }
ui-twitch-seen_minutes = Visto: { $minutes } minutos después del inicio de la partida
ui-twitch-click_to_copy = Haz clic para copiar
ui-twitch-copied = { $name } copiado
ui-twitch-history = Visto en el chat de Twitch en batallas anteriores como { $logins }: { $count ->
    [one] { $count } batalla
   *[other] { $count } batallas
}, la última el { $last }.
ui-twitch-history_not_now = No se vio en el chat de esta batalla.

## ui.renderer
ui-renderer-preparing_export = Preparando exportación...
ui-renderer-encoding = Codificando
ui-renderer-muxing = Multiplexando

## ui.renderer.advantage
ui-renderer-advantage-breakdown = Desglose de ventaja
ui-renderer-advantage-team_eliminated = Un equipo ha sido eliminado
ui-renderer-advantage-score_projection = Proyección de puntuación
ui-renderer-advantage-fleet_power = Poder de flota
ui-renderer-advantage-strategic_threat = Amenaza estratégica
ui-renderer-advantage-total = Total
ui-renderer-advantage-hp_incomplete = Datos de HP/barcos incompletos. Solo se muestran factores de puntuación

## ui.renderer.player_card
ui-renderer-player_card-close = Cerrar
ui-renderer-pin-pin = Fijar enfoque
ui-renderer-pin-unpin = Soltar enfoque
ui-renderer-player_card-empty = No hay nada registrado para este jugador.
ui-renderer-player_card-shows = Contenido de la ficha
ui-renderer-player_card-events = Eventos
ui-renderer-player_card-build = Configuración
ui-renderer-player_card-build_missing = No se registró la configuración de este jugador.
ui-renderer-player_card-build_hidden = Las configuraciones enemigas se muestran al combinar una repetición de su equipo.
ui-renderer-player_card-captain = Capitán: { $name }
ui-renderer-aim-target = Apuntando a { $ship } ({ $player })
ui-renderer-aim-no_target = Ningún barco cerca del punto de mira
ui-renderer-aim-locked = Fijado
ui-renderer-aim-estimated = Estimado a partir del punto de mira
ui-renderer-aim-distance = Punto de mira a { $km } km
ui-renderer-player_event-consumable = Usó { $consumable }
ui-renderer-player_event-support_sent = Envió { $consumable } a { $ship } ({ $player })
ui-renderer-player_event-support_received = Recibió { $consumable } de { $ship } ({ $player })
ui-renderer-support-from = de { $ship } ({ $player })
ui-renderer-support-remaining = quedan { $seconds } s
ui-renderer-support-no_limit = Sin límite de tiempo
ui-renderer-player_event-kill = Destruyó { $ship } ({ $player })
ui-renderer-player_event-death = Destruido por { $ship } ({ $player })
ui-renderer-player_event-death_unattributed = Destruido
ui-renderer-player_event-heavy_damage = Perdió { $hp } PV ({ $percent } %)
ui-renderer-player_event-health_left = Quedan { $left } / { $max } PV
ui-renderer-player_event-cap_entered = Entró en { $cap }
ui-renderer-player_event-cap_captured = Capturó { $cap }

## ui.renderer.context
ui-renderer-context-show_trail = Mostrar estela
ui-renderer-context-disable_other_trails = Desactivar todas las demás estelas
ui-renderer-context-ranges = Alcances
ui-renderer-context-detection = Detección
ui-renderer-context-main_battery = Batería principal
ui-renderer-context-secondary = Secundaria
ui-renderer-context-torpedo = Torpedo
ui-renderer-context-radar = Radar
ui-renderer-context-hydro = Hidroacústica
ui-renderer-context-enable_all = Activar todos
ui-renderer-context-disable_all = Desactivar todos
ui-renderer-context-disable_other_ranges = Desactivar todos los demás alcances
ui-renderer-context-enable_all_ranges = Activar alcances de todos los barcos
ui-renderer-context-realtime_armor = Mostrar blindaje en tiempo real
ui-renderer-context-show_events = Mostrar eventos
ui-renderer-context-show_build = Mostrar configuración

## ui.renderer.controls
ui-renderer-controls-jump_to_start = Ir al inicio
ui-renderer-controls-previous_event = Evento anterior (Shift+Left)
ui-renderer-controls-back_10s = Retroceder 10s (Left)
ui-renderer-controls-forward_10s = Avanzar 10s (Right)
ui-renderer-controls-next_event = Siguiente evento (Shift+Right)
ui-renderer-controls-jump_to_end = Ir al final
ui-renderer-controls-speed = Velocidad de reproducción

## ui.renderer.settings
ui-renderer-settings-title = Configuración de visualización
ui-renderer-settings-ship_settings = Configuración de barcos
ui-renderer-settings-trail_settings = Configuración de estelas
ui-renderer-settings-map_settings = Configuración del mapa
ui-renderer-settings-hud_settings = Configuración del HUD
ui-renderer-settings-self_ship_ranges = Alcances del barco propio
ui-renderer-settings-hp_bars = Barras de PV
ui-renderer-settings-armament = Armamento
ui-renderer-settings-dead_ships = Barcos destruidos
ui-renderer-settings-dead_ship_names = Nombres de barcos destruidos
ui-renderer-settings-player_names = Nombres de jugadores
ui-renderer-settings-ship_ranges = Alcances de barcos
ui-renderer-settings-ship_names = Nombres de barcos
ui-renderer-settings-camera_direction = Dirección de torretas
ui-renderer-settings-heat_trail = Estela de calor
ui-renderer-settings-speed_trails = Estelas de velocidad
ui-renderer-settings-dead_ship_trails = Estelas de barcos destruidos
ui-renderer-settings-buildings = Edificios
ui-renderer-settings-capture_points = Puntos de captura
ui-renderer-settings-consumables = Consumibles
ui-renderer-settings-submarine_surveillance = Vigilancia submarina
ui-renderer-settings-submarine_status = Batería y profundidad del submarino
ui-renderer-settings-pingers = Pulsos de sonar de submarinos
ui-renderer-settings-planes = Aviones
ui-renderer-settings-smoke = Humo
ui-renderer-settings-torpedoes = Torpedos
ui-renderer-settings-tracers = Trazadoras
ui-renderer-settings-battle_result = Resultado de batalla
ui-renderer-settings-buff_counters = Contadores de mejoras
ui-renderer-settings-chat_label = Chat
ui-renderer-settings-kill_feed = Registro de eliminaciones
ui-renderer-settings-score_label = Puntuación
ui-renderer-settings-score_timers = Temporizadores de puntuación
ui-renderer-settings-animations = Animaciones
ui-renderer-settings-team_advantage = Ventaja de equipo
ui-renderer-settings-team_rosters = Listas de equipos
ui-renderer-settings-stats_panel = Panel de estadísticas
ui-renderer-settings-timer = Temporizador
ui-renderer-settings-export_settings = Configuración de exportación
ui-renderer-settings-prefer_cpu = Preferir codificador CPU
ui-renderer-settings-prefer_cpu_tooltip = Usar codificador por software (CPU) en lugar de GPU para exportación de video
ui-renderer-settings-include_pre_battle = Incluir fase previa a la batalla
ui-renderer-settings-include_pre_battle_tooltip = Incluir la aparición y la cuenta regresiva previas al inicio de la batalla en el video exportado
ui-renderer-settings-export_timing = Tiempo del video
ui-renderer-settings-export_timing_length = Ajustar a la duración
ui-renderer-settings-export_timing_speed = Velocidad
ui-renderer-settings-export_timing_result_speed = Se reproduce a unas { $speed }x
ui-renderer-settings-export_timing_result_length = El video dura { $length }
ui-renderer-settings-codec = Códec
ui-renderer-settings-codec_auto = Automático
ui-renderer-settings-save_defaults = Guardar como predeterminado
ui-renderer-settings-save_defaults_done = Guardado como configuración inicial del renderizador
ui-renderer-settings-save_defaults_failed = No se pudieron guardar los valores predeterminados
ui-renderer-settings-event_timeline = Línea de tiempo de eventos

## ui.unpacker
ui-unpacker-assets_bin = Assets.bin
ui-unpacker-loading_assets = Cargando assets.bin...
ui-unpacker-load_failed = Error al cargar: { $error }
ui-no_game_dir-title = Directorio del juego no establecido
ui-no_game_dir-choose = Elegir directorio del juego
ui-no_game_dir-unpacker = Establece el directorio de World of Warships para explorar sus archivos.
ui-no_game_dir-ships = Establece el directorio de World of Warships para cargar los barcos.
ui-unpacker-no_game_data = No se cargaron datos del juego. Configura tu directorio de World of Warships en Configuración.
ui-unpacker-filter_files = Filtrar archivos...
ui-unpacker-search_in_files = Buscar en archivos
ui-unpacker-search_hint = Buscar en archivos...
ui-unpacker-path_filter_hint = Filtro de ruta (ej. *.xml)
ui-unpacker-queue_all_files = Encolar todos los archivos
ui-unpacker-view_as_json = Ver como JSON
ui-unpacker-extract_as_json = Extraer como JSON
ui-unpacker-view_contents = Ver contenido
ui-unpacker-version = Versión:
ui-unpacker-decode_prototypes = Decodificar prototipos como JSON
ui-unpacker-decode_prototypes_tooltip = Decodificar prototipos de Assets.bin compatibles (.visual, .model, .mfm) a JSON al extraer
ui-unpacker-extraction_queue = Cola de extracción
ui-unpacker-collapse_folders = Contraer árbol de carpetas
ui-unpacker-expand_folders = Expandir árbol de carpetas
ui-unpacker-clear_all = Borrar todo
ui-unpacker-browse = Examinar
ui-unpacker-output_dir_hint = Directorio de salida...
ui-unpacker-remove_from_queue = Eliminar de la cola
ui-unpacker-queue_folder = Encolar carpeta completa
ui-unpacker-queue_file = Agregar este archivo a la cola
ui-unpacker-extraction_output = Extraer en
ui-unpacker-queue_empty = Marca un archivo o carpeta en la lista para agregarlo a la cola
ui-unpacker-packages = Paquetes
ui-unpacker-item_count = { $count ->
    [one] { $count } elemento
   *[other] { $count } elementos
}
ui-unpacker-search_title = Búsqueda: { $query }
ui-unpacker-search_in = en { $source }
ui-unpacker-image_decode_failed = No se pudo decodificar esta imagen: { $reason }
ui-unpacker-find = Buscar
ui-unpacker-find_previous = Coincidencia anterior
ui-unpacker-find_next = Coincidencia siguiente
ui-unpacker-find_close = Cerrar búsqueda
ui-unpacker-find_count = { $current } de { $total }
ui-unpacker-find_none = Sin coincidencias
ui-unpacker-find_match_case = Distinguir mayúsculas
ui-unpacker-queue = Cola
ui-unpacker-reveal_in_tree = Mostrar en el árbol de paquetes
ui-unpacker-hit_offset = en { $offset }
ui-unpacker-queued_count = { $count } en cola
ui-unpacker-counting_files = Contando archivos...
ui-unpacker-extracting = Extrayendo { $done } de { $total }
ui-unpacker-extract_failed = Error en la extracción: { $reason }
ui-unpacker-extracted = { $count ->
    [one] Se extrajo { $count } archivo
   *[other] Se extrajeron { $count } archivos
}
ui-unpacker-cancelled = Cancelado después de { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
}
ui-unpacker-extract = { $count ->
    [0] Extraer
    [one] Extraer { $count } elemento
   *[other] Extraer { $count } elementos
}
ui-unpacker-choose_directory = Primero elige un directorio de destino
ui-unpacker-dump_parameters = Exportar GameParams
ui-unpacker-dump_parameters_tooltip = Exportar el GameParams.data de esta build
ui-unpacker-load_a_build = Primero carga una build
ui-unpacker-parameters_written = Parámetros guardados
ui-unpacker-save_parameters_title = Guardar parámetros del juego
ui-unpacker-prototype_written = Prototipo guardado
ui-unpacker-whole_tree = Árbol completo
ui-unpacker-base_only = Solo parámetros base

## ui.unpacker.column
ui-unpacker-column-name = Nombre
ui-unpacker-column-size = Tamaño
ui-unpacker-column-type_col = Tipo

## ui.armor
ui-armor-load_settings = Carga los datos del juego en Configuración para usar el Visor de blindaje.
ui-armor-load_failed = Error al cargar datos del barco: { $error }
ui-armor-empty = Vacío
ui-armor-mirror_cameras = Cámaras en espejo
ui-armor-sync_options = Sincronizar opciones
ui-armor-show_armor_by_default = Mostrar blindaje por defecto
ui-armor-sync_tooltip = Mantener sincronizada la visibilidad del blindaje/casco y las superposiciones de visualización (centro del barco, línea de flotación, anillos de cámara) en todos los paneles
ui-armor-common_settings = Configuración común
ui-armor-tier_filter = Niveles { $lowest } a { $highest }
ui-armor-fortifications = Fortificaciones
ui-armor-show_hidden_ships = Mostrar barcos ocultos
ui-armor-show_hidden_ships_tooltip = Mostrar también los barcos que la lista omite, como los de renta de clan
ui-armor-compare_split = Comparar en nuevo panel
ui-armor-open_in_new_tab = Abrir en una pestaña nueva
ui-armor-export_model = Exportar modelo del barco
ui-armor-export_disclaimer = Estos modelos 3D y texturas son propiedad intelectual de Wargaming y cualquier uso de estos modelos debe cumplir con las leyes locales.
ui-armor-export_button = Exportar
ui-armor-hull_toggle = Casco
ui-armor-splash_tooltip = Alternar visibilidad de la zona de salpicadura
ui-armor-show_hidden = Mostrar ocultos
ui-armor-show_hidden_tooltip = Alternar visibilidad de paneles (posiblemente) ocultos
ui-armor-gaps = Huecos
ui-armor-gaps_tooltip = Resaltar bordes límite donde los paneles de blindaje no conectan (posibles huecos)
ui-armor-display = Visualización
ui-armor-marker_opacity = Opacidad de marcadores
ui-armor-export_tooltip = Exportar modelo del barco a archivo OBJ
ui-armor-pen_check = Comprobación de penetración
ui-armor-trajectory = Trayectoria
ui-armor-trajectory_range = Distancia
ui-armor-trajectory_clear = Borrar todo
ui-armor-arc_heading = Arco { $number }
ui-armor-arc_summary = { $hits ->
    [one] { $hits } impacto
   *[other] { $hits } impactos
}, { $armor }mm a { $range } km
ui-armor-arc_delete = Eliminar este arco
ui-armor-arc_isolate_plates = Aislar placas
ui-armor-arc_isolate_plates_tooltip = Mostrar solo las placas de blindaje que cruzó este arco
ui-armor-arc_isolate_zones = Aislar zonas
ui-armor-arc_isolate_zones_tooltip = Mostrar todas las partes de las zonas de blindaje en las que entró este arco
ui-armor-arc_simulation_caveat = Esta simulación se basa en datos obtenidos por ingeniería inversa y puede no coincidir con cómo el juego calcula la balística.
ui-armor-arc_no_shell = No se disparó ningún proyectil; se muestran las placas cruzadas sin él
ui-armor-arc_detonated_in = Detona dentro de { $zone }
ui-armor-arc_detonated_past_armor = Detona después de todo el blindaje
ui-armor-arc_ricochet = Rebote en { $plate }
ui-armor-arc_shatter = Sin penetración en { $plate }
ui-armor-arc_stopped = Detenido en { $plate }
ui-armor-arc_overpen = Sobrepenetración
ui-armor-arc_overpen_unarmed = Sobrepenetración (la espoleta nunca se armó)
ui-armor-arc_plate_unknown = una placa no registrada
ui-armor-angle_good = menos de 30 grados
ui-armor-angle_mid = 30 a 45 grados
ui-armor-angle_bad = más de 45 grados
ui-armor-trajectory_ship = Barco:
ui-armor-trajectory_select_ship = Seleccionar barco
ui-armor-trajectory_ship_tooltip = Elige el barco que aporta el proyectil de la trayectoria
ui-armor-trajectory_no_ship = Agrega un barco en la sección Barcos para lanzar trayectorias
ui-armor-trajectory_shell = Proyectil:
ui-armor-trajectory_select_shell = Seleccionar proyectil
ui-armor-trajectory_shell_tooltip = Elige el proyectil usado para las trayectorias
ui-armor-continue_ricochet = Continuar tras rebote
ui-armor-splash_mode = Salpicadura
ui-armor-splash_no_data = No hay datos de salpicadura para este barco
ui-armor-splash_no_shells = Agrega un barco con proyectiles HE/SAP a la lista de comparación
ui-armor-splash_tooltip_mode = Haz clic en el blindaje para visualizar el volumen de daño por salpicadura HE
ui-armor-select_ship = Selecciona un barco de la lista
ui-armor-all_btn = Todos
ui-armor-none_btn = Ninguno
ui-armor-opaque = Opaco
ui-armor-upgrade = Mejora:
ui-armor-camo_none = Base (ninguno)
ui-armor-camo_group_universal = Camuflajes universales
ui-armor-camo_group_expendable = Camuflajes consumibles
ui-armor-camo_group_other = Otros camuflajes
ui-armor-show_armor_thickness = Mostrar leyenda de grosor del blindaje
ui-armor-plate_edges = Bordes de placa
ui-armor-waterline = Línea de flotación
ui-armor-camera_rings = Anillos de cámara
ui-armor-realtime_readout = { $health } PV  -  { $hits ->
    [one] { $hits } impacto
   *[other] { $hits } impactos
}
ui-armor-show_camera_rings = Mostrar anillos de cámara
ui-armor-camera_fov = FOV de la cámara
ui-armor-camera_height = Altura de la cámara
ui-armor-show_camera_zoom_path = Mostrar trayectoria de zoom
ui-armor-zoom_path_regular_fov = FOV normal
ui-armor-zoom_path_max_fov = FOV máximo
ui-armor-camera_perspective = Perspectiva de la cámara
ui-armor-perspective_fov = FOV de vista
ui-armor-perspective_projection = Proyección
ui-armor-perspective_proj_game = Juego
ui-armor-perspective_proj_center = Por el centro
ui-armor-ship_center = Centro del barco
ui-armor-grid = Cuadrícula
ui-armor-length_marks = Marcas de longitud
ui-armor-length_readout = Eslora { $length }, manga { $beam }
ui-armor-length_metres = { $value } m
ui-armor-length_centimetres = { $value } cm
ui-armor-filter_options = Filtrar opciones...
ui-armor-filter_zones = Filtrar zonas...
ui-armor-filter_parts = Filtrar piezas...
ui-armor-tree_matches = Coincidencias: { $count }
ui-armor-tree_no_matches = Sin coincidencias
ui-armor-no_matching_options = Ninguna opción coincide con el filtro
ui-armor-opacity = Opacidad
ui-armor-opaque_hull = Casco opaco
ui-armor-lighting = Iluminación del casco
ui-armor-lighting_enabled = Activar iluminación
ui-armor-lighting_preset_ingame = En el juego
ui-armor-lighting_preset_flat = Plana
ui-armor-lighting_preset_studio = Estudio
ui-armor-lighting_flat = Plana (ambiente)
ui-armor-lighting_intensity = Intensidad de luz
ui-armor-lighting_azimuth = Azimut de luz
ui-armor-lighting_elevation = Elevación de luz
ui-armor-lighting_rim = Reborde
ui-armor-lighting_specular = Especular
ui-armor-lighting_shininess = Brillo especular
ui-armor-lighting_key_color = Color principal
ui-armor-lighting_ambient_color = Color ambiente
ui-armor-zero_mm_plates = Placas de 0 mm
ui-armor-armor_opacity = Opacidad del blindaje
ui-armor-ballistic_disclaimer = Los resultados balísticos se basan en ingeniería inversa/estimaciones de cómo funciona la simulación
ui-armor-roll = Balanceo
ui-armor-section = Sección
ui-armor-reset_plates = Restablecer placas
ui-armor-armor_options = Blindaje
ui-armor-no_ship_loaded = Ningún barco cargado
ui-armor-lod = LOD:
ui-armor-lod_highest = 0 (máximo)
ui-armor-camouflage = Camuflaje
ui-armor-ships = Barcos
ui-armor-compare = Comparar
ui-armor-compare_tooltip = Abrir un nuevo panel de comparación, o haz clic derecho en un barco para compararlo
ui-armor-mirror_cameras_tooltip = Mover juntas las cámaras de todos los paneles
ui-armor-show_armor_by_default_tooltip = Abrir los modelos mostrando el blindaje en lugar del casco
ui-armor-xray_highlight = Resaltado de rayos X al pasar el cursor por la vista
ui-armor-xray_always = Siempre
ui-armor-xray_while_held = Al mantener { $key }
ui-armor-xray_off = Desactivado
ui-armor-stack_panes = Apilar paneles
ui-armor-stack_panes_tooltip = Colocar los paneles de comparación uno encima de otro en lugar de lado a lado
ui-armor-viewports = Vistas
ui-armor-options_panel = Panel de opciones
ui-armor-options_pane = Panel { $number } de { $count }
ui-armor-splash_boxes = Zonas de daño por salpicadura
ui-armor-cast_here_hint = Mantén { $key } y haz clic para disparar un proyectil aquí
ui-armor-trajectory_next_cast = Siguiente disparo
ui-armor-arc_pick_hint = Haz clic en un marcador para editar su arco.
ui-armor-arc_marker_tooltip = Arco { $number }. Haz clic para editarlo. Clic derecho para eliminarlo.
ui-armor-zone_toggle_tooltip = Muestra u oculta todas las placas de esta zona. Mantén { $key } para mostrar solo esta zona.
ui-armor-mode_solo_zone = solo esta zona
ui-armor-mode_cast_trajectory = disparar trayectoria
ui-armor-loading_catalog = Cargando catálogo de barcos...
ui-armor-legend_collapse = Contraer
ui-armor-legend_hide = Ocultar leyenda
ui-armor-armor_thickness_title = Grosor del blindaje
ui-armor-initializing = Inicializando vista 3D...
ui-armor-init_failed = No se pudo inicializar la vista de blindaje: { $reason }
ui-armor-loading_named_ship = Cargando { $ship }...
ui-armor-options = Opciones

## ui.armor.compass
ui-armor-compass-north = N
ui-armor-compass-east = E
ui-armor-compass-south = S
ui-armor-compass-west = O

## ui.armor.realtime
ui-armor-realtime-incoming_fire = Fuego entrante
ui-armor-realtime-attacker_filter = Filtro de atacantes
ui-armor-realtime-all_enemies = Todos los enemigos
ui-armor-realtime-show_secondaries = Mostrar armamento secundario
ui-armor-realtime-seek_to_salvo = Ir a la salva
ui-armor-realtime-no_data = Los datos de proyectiles ya no están disponibles
ui-armor-realtime-sim_agrees = Simulación coincide
ui-armor-realtime-sim_unchecked = { $count ->
    [one] No se pudo simular { $count } proyectil
   *[other] No se pudieron simular { $count } proyectiles
}
ui-armor-realtime-sim_rng_zone = Zona RNG ({ $angle } grados en { $from }-{ $to })
ui-armor-realtime-sim_disagrees = Sim.: { $sim } / Servidor: { $server }
ui-armor-realtime-no_armor_hit = No se impactaron placas de blindaje
ui-armor-realtime-tracked = { $salvos ->
    [one] { $salvos } salva
   *[other] { $salvos } salvas
}, { $shells ->
    [one] { $shells } proyectil registrado
   *[other] { $shells } proyectiles registrados
}
ui-armor-realtime-nothing_landed = Aún no ha impactado nada en este barco
ui-armor-realtime-shells = { $count }x
ui-armor-realtime-salvo_shell = { $caliber } mm { $shell }
ui-armor-realtime-salvo_range = { $km } km
ui-armor-realtime-unknown_attacker = Barco { $id }
ui-armor-realtime-server_outcome = Servidor: { $outcome }
ui-armor-realtime-not_cast = No se puede seguir este proyectil a través del casco: no se registró su vuelo o la posición del barco
ui-armor-realtime-pick_hint = Haz clic en una salva o un proyectil para seguirlo a través del casco

## ui.armor.plates
ui-armor-plates-heading = Placas impactadas ({ $count })
ui-armor-plates-arrival = { $velocity } m/s al impactar, { $time } s de vuelo, cayendo a { $fall } deg
ui-armor-plates-overmatch = Sobrecalibre: { $penetration } mm de penetración a { $velocity } m/s
ui-armor-plates-penetrated = Penetra: { $penetration } mm contra { $effective } mm efectivos a { $velocity } m/s
ui-armor-plates-ricochet = Rebote a { $angle } deg
ui-armor-plates-shatter = Se rompe: { $penetration } mm contra { $effective } mm efectivos
ui-armor-plates-fuse_armed = Espoleta armada
ui-armor-plates-detonation = Detona dentro de { $zone }, { $distance } m después de la placa #{ $number }
ui-armor-plates-detonation_past_armor = Detona más allá de todo el blindaje, { $distance } m después de la placa #{ $number }
ui-armor-plates-flat_penetrates = { $ammo } penetra: { $penetration } mm contra { $thickness } mm
ui-armor-plates-flat_shatters = { $ammo } se rompe: { $penetration } mm contra { $thickness } mm
ui-armor-plates-server_angle = servidor { $angle } deg

## advantage
advantage-absolute = Absoluta
advantage-strong = Fuerte
advantage-moderate = Moderada
advantage-weak = Débil
renderer-roster-allies = Aliados
renderer-roster-enemies = Enemigos
renderer-roster-alive = { $alive } / { $total } vivos
renderer-roster-ping = PING { $hits }

## ui.search
ui-search-edit_value = Editar valor
ui-search-add_filter = Agregar filtro
ui-search-pill_select = Seleccionar
ui-search-pill_deselect = Deseleccionar
ui-search-pill_group_all = Agrupar con Y
ui-search-pill_group_any = Agrupar con O
ui-search-pill_ungroup = Desagrupar
ui-search-pill_negate = Negar
ui-search-pill_flip_connector = Alternar Y/O
ui-search-pill_delete = Eliminar
ui-search-invalid_value = Valor de filtro no válido. Corrígelo o presiona Escape para cancelar.
ui-search-bar-context_value = Valor
ui-search-bar-context_preset = Preajuste
ui-search-bar-context_match = Partida
ui-search-bar-context_roster = Jugadores
ui-search-bar-clear_selection = Borrar selección
ui-search-match_count_truncated = { $count }+ partidas
ui-search-outcome_win = Victoria
ui-search-outcome_loss = Derrota
ui-search-outcome_draw = Empate
ui-search-outcome_unknown = Desconocido
ui-search-bool_true = verdadero
ui-search-bool_false = falso
ui-search-match_count = { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
}
ui-search-row_actions_hint = Acciones de la repetición (o haz clic derecho en la fila)
ui-search-looking_up_values = Buscando valores...
ui-search-type_a_query = Escribe una consulta y presiona Enter
ui-search-parse_failed = No se pudo interpretar esa consulta: { $reason }
ui-search-searching = Buscando...
ui-search-failed = La búsqueda falló: { $reason }
ui-search-no_matches = Sin coincidencias
ui-search-game_mode_gap_hint = { $count ->
    [one] { $count } partida indexada no tiene modo de juego registrado. Usa Reindexar todas las repeticiones en Configuración para completarlo.
   *[other] { $count } partidas indexadas no tienen modo de juego registrado. Usa Reindexar todas las repeticiones en Configuración para completarlos.
}
ui-search-open_missing = El archivo de repetición ya no existe
ui-search-free_text = contiene "{ $text }"
ui-search-quant_any = cualquier
ui-search-quant_none = ningún
ui-search-quant_ge = { $n } o más
ui-search-quant_eq = exactamente { $n }
ui-search-quant_le = como máximo { $n }
ui-search-quant_gt = más de { $n }
ui-search-quant_lt = menos de { $n }
ui-search-quant_ne = distinto de { $n }
ui-search-scope_self = Mi
ui-search-scope_ally = Aliado
ui-search-scope_enemy = Enemigo
ui-search-scope_div = Div

## ui.search.suggest
ui-search-suggest-preset_divmate_test_ship = Alguien en mi división jugó un barco de prueba
ui-search-suggest-preset_no_enemy_cv = Sin portaaviones enemigo
ui-search-suggest-preset_all_enemies_died = Todos los enemigos murieron
ui-search-suggest-preset_high_damage_enemies = 3 o más enemigos con más de 100k
ui-search-suggest-preset_stream_sniper = Contiene un stream sniper
ui-search-suggest-preset_i_survived = Sobreviví
ui-search-suggest-preset_i_disconnected = Me desconecté
ui-search-suggest-my_damage = Mi daño
ui-search-suggest-enemy_ship = Barco enemigo
ui-search-suggest-allied_ship = Barco aliado
ui-search-suggest-player_in_match = El jugador estuvo en la partida
ui-search-suggest-someone_in_division = Alguien en mi división
ui-search-suggest-scope_self = Mi
ui-search-suggest-scope_ally = Aliado
ui-search-suggest-scope_enemy = Enemigo
ui-search-suggest-scope_division = División
ui-search-suggest-scope_anyone = Cualquier jugador

## ui.search.field
ui-search-field-outcome = Resultado
ui-search-field-map = Mapa
ui-search-field-class = Clase
ui-search-field-tier = Nivel
ui-search-field-date = Fecha
ui-search-field-player_present = Jugador
ui-search-field-group = Grupo de repeticiones
ui-search-field-stat_damage = Daño
ui-search-field-stat_kills = Eliminaciones
ui-search-field-stat_spotting = Avistamiento
ui-search-field-stat_potential = Daño potencial
ui-search-field-stat_received = Daño recibido
ui-search-field-stat_planes_killed = Aviones derribados
ui-search-field-stat_anti_air_damage = Daño antiaéreo
ui-search-field-stat_pr = PR
ui-search-field-rating = Categoría de PR
ui-search-field-stat_survived = Sobrevivió
ui-search-field-stat_disconnected = Desconectado
ui-search-field-game_type = Tipo de juego
ui-search-field-game_mode = Modo de juego
ui-search-field-match_group = Grupo de partida
ui-search-field-build = Build
ui-search-field-results_available = Resultados disponibles
ui-search-field-relation = Relación
ui-search-field-division = División
ui-search-field-name = Nombre
ui-search-field-clan = Clan
ui-search-field-realm = Servidor
ui-search-field-ship = Barco
ui-search-field-ship_index = Índice del barco
ui-search-field-nation = Nación
ui-search-field-test_ship = Barco de prueba
ui-search-field-base_credits = Créditos base
ui-search-field-gross_credits = Créditos obtenidos
ui-search-field-battle_cost = Costo de la batalla
ui-search-field-net_credits = Créditos netos
ui-search-field-ship_xp = XP del barco
ui-search-field-free_xp = XP libre
ui-search-field-stream_sniper = Stream sniper
ui-search-field-sniper_login = Login de Twitch del sniper

## ui.search.op
ui-search-op-contains = contiene
ui-search-op-equals = es igual a
ui-search-op-not_equals = no es igual a
ui-search-op-eq = =
ui-search-op-ne = !=
ui-search-op-gt = >
ui-search-op-ge = >=
ui-search-op-lt = <
ui-search-op-le = <=
ui-search-op-is = es
ui-search-op-is_not = no es
ui-search-op-is_set = tiene valor
ui-search-op-is_not_set = no tiene valor

## ui.search.value
ui-search-value-relation_self = Propio
ui-search-value-relation_ally = Aliado
ui-search-value-relation_enemy = Enemigo
ui-search-value-division_mine = Mía
ui-search-value-division_any = Cualquiera
ui-search-value-division_none = Ninguna
ui-search-value-class_air_carrier = Portaaviones
ui-search-value-class_battleship = Acorazado
ui-search-value-class_cruiser = Crucero
ui-search-value-class_destroyer = Destructor
ui-search-value-class_submarine = Submarino
ui-search-value-class_auxiliary = Auxiliar
ui-search-value-rating_bad = Malo
ui-search-value-rating_below_average = Bajo el promedio
ui-search-value-rating_average = Promedio
ui-search-value-rating_good = Bueno
ui-search-value-rating_very_good = Muy bueno
ui-search-value-rating_great = Excelente
ui-search-value-rating_unicum = Unicum
ui-search-value-rating_super_unicum = Súper Unicum
ui-search-value-game_mode_test = Prueba
ui-search-value-game_mode_standard = Estándar
ui-search-value-game_mode_singlebase = Base única
ui-search-value-game_mode_domination = Dominación
ui-search-value-game_mode_tutorial = Tutorial
ui-search-value-game_mode_megabase = Megabase
ui-search-value-game_mode_forts = Fuertes
ui-search-value-game_mode_standard_domination = Dominación estándar
ui-search-value-game_mode_epicenter = Epicentro
ui-search-value-game_mode_assault_defense = Defensa de asalto
ui-search-value-game_mode_pve = PVE
ui-search-value-game_mode_arms_race = Carrera armamentista
ui-search-value-game_mode_epicenter_ring = Anillo de epicentro
ui-search-value-game_mode_anti_standard = Antiestándar
ui-search-value-game_mode_attack_defense = Ataque y defensa
ui-search-value-game_mode_torpedo_beat = Batalla de torpedos
ui-search-value-game_mode_team_battle_royale = Battle Royale por equipos
ui-search-value-game_mode_escape_to_portal = Escapar al portal
ui-search-value-game_mode_domination_asymm = Dominación asimétrica
ui-search-value-game_mode_key_battle = Batalla clave
ui-search-value-game_mode_portal_2021 = Portal 2021
ui-search-value-game_mode_team_battle_royale_2021 = Battle Royale por equipos 2021
ui-search-value-game_mode_convoy_event = Evento de convoy
ui-search-value-game_mode_convoy_airship = Convoy de dirigible
ui-search-value-game_mode_two_teams_battle_royale = Battle Royale de dos equipos
ui-search-value-game_mode_pinata_event = Evento piñata
ui-search-value-game_mode_respawns = Reapariciones
ui-search-value-game_mode_respawns_sectors = Reapariciones por sectores

## ui.search.column
ui-search-column-date = Fecha
ui-search-column-map = Mapa
ui-search-column-mode = Modo
ui-search-column-ship = Tu barco
ui-search-column-result = Resultado
ui-search-column-damage = Daño
ui-search-column-kills = Eliminaciones
ui-search-column-pr = PR
ui-search-column-mc = CP

## ui.settings.index
ui-settings-index-heading = Índice de repeticiones
ui-settings-index-description = El registro con búsqueda de cada repetición de tu directorio
ui-settings-index-build = Crear índice
ui-settings-index-rebuild = Reindexar todo
ui-settings-index-rebuild_hint = Vuelve a leer cada repetición, para las filas que un análisis anterior obtuvo mal. Crear índice solo lee lo que falta.
ui-settings-index-progress = { $done } de { $total } leídas, { $failed } no se pudieron leer
ui-settings-index-progress_skipped = { $done } de { $total } leídas, { $skipped } ya estaban, { $failed } no se pudieron leer
ui-settings-index-built = { $indexed ->
    [one] Se indexó { $indexed } repetición
   *[other] Se indexaron { $indexed } repeticiones
}, { $failed ->
    [one] { $failed } no se pudo leer
   *[other] { $failed } no se pudieron leer
}
ui-settings-index-built_with_skipped = { $indexed ->
    [one] Se indexó { $indexed } repetición
   *[other] Se indexaron { $indexed } repeticiones
}, { $skipped ->
    [one] { $skipped } ya estaba
   *[other] { $skipped } ya estaban
}, { $failed ->
    [one] { $failed } no se pudo leer
   *[other] { $failed } no se pudieron leer
}

## ui.settings
ui-settings-loading = Cargando configuración...
ui-settings-load_failed = Error al cargar la configuración
ui-settings-not_set = (sin configurar)

## ui.settings.panel
ui-settings-panel-mcp = Servidor MCP
ui-settings-panel-local_api = API local
ui-settings-panel-open = Abrir configuración
ui-settings-panel-search_placeholder = Buscar en la configuración
ui-settings-panel-count = { $count ->
    [one] { $count } opción
   *[other] { $count } opciones
}
ui-settings-panel-no_matches = Ninguna opción coincide con la búsqueda
ui-settings-panel-close = Cerrar configuración
ui-settings-panel-in_error = { $name }: una opción requiere atención
ui-settings-panel-general = General
ui-settings-panel-appearance = Apariencia
ui-settings-panel-game = World of Warships
ui-settings-panel-replays = Repeticiones
ui-settings-panel-collaboration = Colaboración
ui-settings-panel-twitch = Twitch
ui-settings-panel-renderer = Renderizador de repeticiones
ui-settings-panel-language_description = Idioma de la interfaz
ui-settings-panel-data_sharing_description = Qué se envía a ShipBuilds.com después de las batallas clasificatorias y aleatorias
ui-settings-panel-code_integrity_description = Si puede cargarse en esta aplicación código no firmado por Microsoft
ui-settings-panel-check_for_updates_description = Buscar una versión más reciente cada vez que se inicia la aplicación
ui-settings-panel-data_folder = Carpeta de datos de la aplicación
ui-settings-panel-theme_description = Colores de la interfaz. Señala una opción para previsualizarla.
ui-settings-panel-zoom_description = Tamaño de todo el texto y los controles
ui-settings-panel-zoom = Zoom
ui-settings-panel-zoom_shortcuts = { $zoom_in } amplía, { $zoom_out } reduce, { $reset } vuelve a 1x
ui-settings-panel-zoom_changed = Zoom: { $factor }x
ui-settings-panel-cache_directory = Directorio de caché
ui-settings-panel-cache_directory_description = Dónde se guardan las configuraciones en caché
ui-settings-panel-cached_builds = Configuraciones en caché
ui-settings-panel-current_path_description = El archivo de repetición abierto más recientemente
ui-settings-panel-show_damage_dealt_bar_description = Dibujar la barra de tipos de daño bajo el daño infligido en la tabla de jugadores de la repetición
ui-settings-panel-show_damage_received_bar_description = Dibujar la barra de tipos de daño bajo el daño recibido en la tabla de jugadores de la repetición
ui-settings-panel-show_nation_flags_description = Dibujar la bandera de nación de cada barco en la tabla de jugadores de la repetición
ui-settings-panel-auto_export_description = Escribir los datos de cada batalla en un archivo con el formato y el directorio elegidos
ui-settings-panel-display_name_description = El nombre que ven los demás en una sesión
ui-settings-panel-get_token_description = Abrir una página de inicio de sesión que emite un token de chat
ui-settings-panel-token = Token de inicio de sesión
ui-settings-panel-monitored_channel_description = Canal a observar. Déjalo vacío para observar el tuyo.
ui-settings-panel-armor_defaults = Valores predeterminados guardados

## ui.settings.licenses
ui-settings-licenses-title = Acerca de y licencias
ui-settings-licenses-back = Volver a la configuración
ui-settings-licenses-third_party_intro = Esta aplicación contiene los componentes de terceros que se indican a continuación. Selecciona una entrada para ver los paquetes que la usan y el texto completo de su licencia.

## ui.settings.armor
ui-settings-armor-no_defaults = (sin valores predeterminados guardados)
ui-settings-armor-xray_highlight_description = Cuándo el resaltado de una parte bajo el cursor se ve a través de lo que tiene delante
ui-settings-armor-display_defaults = Visualización predeterminada
ui-settings-armor-display_defaults_description = Con qué se abre un nuevo panel del Visor de modelos. Cambiarlos en el Visor de modelos los guarda aquí.
ui-settings-armor-opacity_defaults = Opacidad predeterminada
ui-settings-armor-opacity_defaults_description = La opacidad del blindaje y de la línea de flotación con la que se abre un nuevo panel del Visor de modelos
ui-settings-armor-lighting_defaults_description = Si un nuevo panel del Visor de modelos ilumina el casco y el preajuste con el que empieza su iluminación
ui-settings-armor-hull_all_visible = Mostrar todo el casco
ui-settings-armor-armor_all_visible = Mostrar todo el blindaje
ui-settings-armor-waterline_opacity = Opacidad de la línea de flotación

## ui.app
ui-app-status_cache_checking = Comprobando la caché de datos del juego
ui-app-status_cache_validating = Verificando la caché de datos del juego
ui-app-status_cache_downloading = Descargando datos del juego
ui-app-status_cache_planning = Consultando qué datos del juego están publicados
ui-app-drop_to_load = Suelta para cargar { $file }
ui-app-drop_to_list = Suelta para listar las repeticiones de { $folder }
ui-app-drop_to_list_replays = Suelta para listar { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
}
ui-app-drop_to_list_folders = Suelta para listar las repeticiones de { $count ->
    [one] { $count } carpeta
   *[other] { $count } carpetas
}
ui-app-drop_to_open_and_list = Suelta para abrir { $file } y listar las repeticiones de { $folders }
ui-app-drop_to_list_replays_and_folders = Suelta para listar { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
} y las repeticiones de { $folders }
ui-app-drop_folder_count = { $count ->
    [one] { $count } carpeta
   *[other] { $count } carpetas
}
ui-app-reading_replay = Leyendo { $replay }
ui-app-reading_replays = Leyendo { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
}
ui-app-status_constants_generating = Actualizando las constantes del juego para { $version }
ui-app-worker_constants = El proceso de constantes del juego
ui-app-worker_live_match = El monitor de batalla
ui-app-worker_replay_loader = El cargador de repeticiones
ui-app-worker_restarting = { $worker } se detuvo y se está reiniciando
ui-app-worker_stalled = { $worker } no responde
ui-app-worker_stopped = { $worker } se detuvo
ui-app-status_indexing = Indexando repeticiones
ui-app-status_of = { $done } de { $total }
ui-app-status_tasks = { $count ->
    [one] { $count } tarea en curso
   *[other] { $count } tareas en curso
}
ui-app-status_show_panel = Mostrar panel: { $panel }
ui-app-status_hide_panel = Ocultar panel: { $panel }
ui-app-panel_left = Izquierda
ui-app-panel_right = Derecha
ui-app-panel_bottom = Inferior
ui-app-debug_build = Compilación de depuración

## ui.palette
ui-palette-title = Comandos
ui-palette-placeholder = Escribe un comando o busca...
ui-palette-go_to = Ir a: { $tab }
ui-palette-advanced_search = Búsqueda avanzada...
ui-palette-set_theme = Tema: { $theme }
ui-palette-games_i_died_in = Partidas en las que morí
ui-palette-games_i_won = Partidas que gané
ui-palette-send_all_replays = Enviar todas las repeticiones a ShipBuilds
ui-palette-send_all_replays_again = Enviar todas las repeticiones a ShipBuilds (ignorar el registro)
ui-palette-generate_stats_card = Generar tarjeta de estadísticas de las repeticiones seleccionadas
ui-palette-search_players = Buscar jugadores...
ui-palette-my_matches_in_ship = Mis partidas con el barco...
ui-palette-open_ship_in_armor_viewer = Abrir barco en el visor de modelos...
ui-palette-open_ship_in_shiptool = Abrir barco en ShipTool...
ui-palette-players_title = Buscar jugadores
ui-palette-my_ships_title = Mis partidas con el barco
ui-palette-armor_ships_title = Abrir barco en el visor de modelos
ui-palette-shiptool_ships_title = Abrir barco en ShipTool
ui-palette-players_placeholder = Buscar jugadores por nombre...
ui-palette-my_ships_placeholder = Buscar barcos que has jugado...
ui-palette-armor_ships_placeholder = Buscar cualquier barco por nombre...
ui-palette-armor_ship_row = { $name } -- Nivel { $tier } { $class }, { $nation }
ui-palette-back_hint = Esc: atrás
ui-palette-ships_loading = Cargando la lista de barcos...
ui-palette-ships_unavailable = Sin lista de barcos: { $reason }
ui-palette-matches_found = { $count ->
    [one] { $count } coincidencia
   *[other] { $count } coincidencias
}
ui-palette-sample_stats = Depuración: mostrar datos de ejemplo en Estadísticas
ui-palette-restore_stats = Depuración: mostrar datos registrados en Estadísticas

## ui.replay.hover
ui-replay-hover-ship = Barco
ui-replay-hover-map = Mapa
ui-replay-hover-mode = Modo
ui-replay-hover-blank_mode = Vacío
ui-replay-hover-played = Jugada
ui-replay-hover-stats = Estadísticas
ui-replay-hover-damage = Daño
ui-replay-hover-kills = Eliminaciones
ui-replay-hover-result = Resultado
ui-replay-hover-division = División
ui-replay-hover-twitch = Chat de Twitch
ui-replay-hover-gross_credits = Créditos obtenidos
ui-replay-hover-battle_cost = Costo de la batalla
ui-replay-hover-net_credits = Créditos netos

## ui.replay.renderer
ui-replay-renderer-export_video = Renderizar a video
ui-replay-renderer-export_clipboard = Renderizar al portapapeles
ui-replay-renderer-export_saved = Video guardado en { $path }
ui-replay-renderer-export_copied = Video copiado al portapapeles
ui-replay-renderer-export_not_written = No se pudo renderizar el video: { $reason }
ui-replay-renderer-pop_out = Abrir en su propia ventana
ui-replay-renderer-export_path_unusable = No se puede escribir en esa ubicación
ui-replay-renderer-batch_started = Renderizando { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
} en { $dir }
ui-replay-renderer-batch_finished = { $written ->
    [one] Se renderizó { $written } repetición
   *[other] Se renderizaron { $written } repeticiones
}; { $failed ->
    [one] { $failed } no se pudo renderizar
   *[other] { $failed } no se pudieron renderizar
}
ui-replay-renderer-batch_all_written = { $written ->
    [one] Se renderizó { $written } repetición
   *[other] Se renderizaron { $written } repeticiones
}
ui-replay-renderer-batch_copied = { $written ->
    [one] Se renderizó { $written } repetición y se copió al portapapeles
   *[other] Se renderizaron { $written } repeticiones y se copiaron al portapapeles
}
ui-replay-renderer-batch_clipboard_failed = No se pudieron copiar los videos renderizados al portapapeles: { $reason }
ui-replay-renderer-draw_failed = No se pudo dibujar la batalla: { $reason }
ui-replay-renderer-batch_progress = Renderizando { $done } de { $total }: { $replay }
ui-replay-renderer-batch_stopped = El renderizado en { $dir } se detuvo por un error interno: { $reason }
ui-replay-renderer-baking = Leyendo la repetición y recorriendo la batalla...
ui-replay-renderer-failed = No se pudo reproducir esta repetición
ui-replay-renderer-play = Reproducir
ui-replay-renderer-pause = Pausar

## ui.renderer.annotations
ui-renderer-annotations-title = Herramientas de dibujo
ui-renderer-annotations-pin = Fijar herramientas de dibujo
ui-renderer-annotations-unpin = Desfijar herramientas de dibujo
ui-renderer-annotations-undo = Deshacer
ui-renderer-annotations-redo = Rehacer
ui-renderer-annotations-ship_hint = Buscar un barco
ui-renderer-annotations-no_ship = Ningún barco elegido
ui-renderer-annotations-nib = Grosor del trazo
ui-renderer-annotations-thinner = Trazo más delgado
ui-renderer-annotations-thicker = Trazo más grueso
ui-renderer-annotations-shortcuts_title = Atajos de teclado
ui-renderer-annotations-shortcuts_tools = Herramientas
ui-renderer-annotations-shortcuts_actions = Acciones
ui-renderer-annotations-tool_select = Seleccionar
ui-renderer-annotations-tool_arrow = Flecha
ui-renderer-annotations-tool_freehand = Mano alzada
ui-renderer-annotations-tool_line = Línea
ui-renderer-annotations-tool_circle = Círculo
ui-renderer-annotations-tool_rectangle = Rectángulo
ui-renderer-annotations-tool_triangle = Triángulo
ui-renderer-annotations-tool_measurement = Medición
ui-renderer-annotations-tool_text = Texto
ui-renderer-annotations-tool_eraser = Borrador
ui-renderer-annotations-action_undo = Deshacer
ui-renderer-annotations-action_multi_select = Selección múltiple
ui-renderer-annotations-action_stroke_width = Grosor del trazo
ui-renderer-annotations-action_delete = Eliminar
ui-renderer-annotations-action_cancel = Cancelar / Deseleccionar
ui-renderer-annotations-toggle_fill = Haz clic de nuevo para alternar el relleno
ui-renderer-annotations-clear_all = Borrar todo
ui-renderer-annotations-edit = Editar dibujo
ui-renderer-annotations-size = Tamaño
ui-renderer-annotations-color = Color
ui-renderer-annotations-custom_ink = Color personalizado
ui-renderer-annotations-filled = Relleno
ui-renderer-annotations-locked = Anotaciones bloqueadas por el anfitrión
ui-renderer-annotations-text = Palabras
ui-renderer-annotations-text_hint = Escribe y luego presiona Enter
ui-renderer-annotations-text_size = Tamaño del texto
ui-renderer-annotations-smaller_text = Texto más pequeño
ui-renderer-annotations-larger_text = Texto más grande

## ui.armor.cast
ui-armor-cast-prompt = { $key }+clic en el casco para agregar un punto de impacto
ui-armor-cast-empty = Todavía no hay puntos de impacto
ui-armor-cast-miss_nothing_under_pointer = No hay ninguna placa de blindaje bajo el cursor
ui-armor-cast-miss_thickness_unknown = Las placas de este modelo no tienen un grosor conocido contra el cual disparar
ui-armor-cast-miss_no_plate_on_path = La trayectoria del proyectil desde este ángulo no cruza ninguna placa de blindaje

## ui.armor.pen
ui-armor-pen-search_hint = Buscar barcos para comparar...
ui-armor-pen-add_a_ship = Busca y agrega barcos arriba para comparar la penetración
ui-armor-pen-hover_a_plate = Pasa el cursor sobre una placa del barco para comprobarla
ui-armor-pen-awaiting_plate = pasa el cursor sobre una placa
ui-armor-pen-clear_all = Borrar todo
ui-armor-pen-remove = Quitar de la comparación
ui-armor-pen-firing_ship_tooltip = Usar los proyectiles de este barco para las trayectorias
ui-armor-pen-use_for_trajectory = Usar para trayectoria
ui-armor-pen-no_shells = { $ship } no tiene proyectiles de batería principal
ui-armor-pen-ifhe = IFHE
ui-armor-pen-ifhe_tooltip = Espoleta de Inercia para Proyectiles HE aumenta la penetración HE en un cuarto
ui-armor-pen-ifhe_applied = IFHE aplicado: penetración HE +25%
ui-armor-pen-penetrates = penetra
ui-armor-pen-overmatches = sobrepasa el blindaje
ui-armor-pen-shatters = no penetra
ui-armor-pen-angle_dependent = depende del ángulo
ui-armor-pen-no_data = sin datos de penetración

## ui.armor.splash
ui-armor-splash-hint = Haz clic en el blindaje en el modo de salpicadura para ver qué zonas alcanza una explosión
ui-armor-splash-half_extent = Semiextensión de la explosión: { $value } unidades del modelo
ui-armor-splash-triangles = Triángulos de blindaje en la explosión: { $total }, penetrados: { $penetrated }
ui-armor-splash-no_zones = Ninguna zona de daño por salpicadura se superpone en este punto
ui-armor-splash-zones = Zonas en la explosión
ui-armor-splash-direct_hit = Impacto directo
ui-armor-splash-hp = { $value } PV
ui-armor-splash-section = Zonas de daño por salpicadura

## ui.armor.export
ui-armor-export-hull = Casco
ui-armor-export-contents = Contenido
ui-armor-export-contents_mesh = Malla
ui-armor-export-contents_armor = Blindaje
ui-armor-export-contents_both = Malla y blindaje
ui-armor-export-lod = Detalle de la malla
ui-armor-export-lod_tooltip = 0 es el máximo detalle. El blindaje no tiene niveles de detalle y no se ve afectado.
ui-armor-export-res = Resolución de texturas
ui-armor-export-res_full = Completa
ui-armor-export-res_2048 = 2048 px
ui-armor-export-res_1024 = 1024 px
ui-armor-export-res_512 = 512 px
ui-armor-export-camos = Camuflajes
ui-armor-export-camo_select_none = No seleccionar ninguno
ui-armor-export-camo_reset = Restablecer predeterminados
ui-armor-export-loading_details = Cargando...
ui-armor-export-size_estimate = Tamaño estimado del archivo: { $size }
ui-armor-export-size_breakdown = Geometría { $geometry } (exacto), texturas { $textures } (estimado)
ui-armor-export-size_incomplete = No se pudo calcular el tamaño de { $count ->
    [one] { $count } camuflaje
   *[other] { $count } camuflajes
}; el tamaño puede estar incompleto
ui-armor-export-exporting = Exportando { $ship }...
ui-armor-export-already_running = Ya hay una exportación en curso
ui-armor-export-exported = { $ship } exportado
ui-armor-export-exported_with_size = { $ship } exportado ({ $size })
ui-armor-export-vehicle_not_found = No se encontró el vehículo
ui-armor-export-export_failed = Error en la exportación: { $error }

## ui.tactics
ui-tactics-a_peers_board = Una pizarra compartida por otra persona en esta sesión
ui-tactics-map = Mapa
ui-tactics-map_hint = Buscar un mapa
ui-tactics-mode = Modo
ui-tactics-pick_a_map = Elige un mapa para dibujar
ui-tactics-drawing = Dibujando el mapa...
ui-tactics-reset_view = Restablecer vista
ui-tactics-add_cap = Agregar punto
ui-tactics-add_cap_tooltip = Colocar un punto de captura con el siguiente clic en el mapa
ui-tactics-selected_cap = Punto { $letter }
ui-tactics-cap_radius = { $km } km
ui-tactics-cap_team = Equipo
ui-tactics-cap_team_tooltip = Cambiar el equipo del punto de captura seleccionado
ui-tactics-cap_letter = Letra
ui-tactics-cap_letter_tooltip = Cambiar la letra del punto de captura seleccionado
ui-tactics-team_neutral = Neutral
ui-tactics-team_one = Equipo 1 (verde)
ui-tactics-team_two = Equipo 2 (rojo)
ui-tactics-delete_cap = Eliminar
ui-tactics-delete_cap_tooltip = Quitar el punto de captura seleccionado
ui-tactics-cap_replay_delete_tooltip = Un punto de captura cargado de una repetición no se puede eliminar
ui-tactics-cap_narrow_tooltip = Reducir el radio del punto de captura seleccionado
ui-tactics-cap_widen_tooltip = Aumentar el radio del punto de captura seleccionado
ui-tactics-undo_tooltip = Deshacer el último cambio en la pizarra ({ $shortcut })
ui-tactics-redo_tooltip = Rehacer el último cambio deshecho en la pizarra ({ $shortcut } o { $alternate })
ui-tactics-clear_caps = Borrar puntos agregados
ui-tactics-clear_added_caps_tooltip = Quitar los puntos de captura agregados por el usuario
ui-tactics-preset_name = Nombre de la pizarra
ui-tactics-preset_save = Guardar
ui-tactics-preset_delete = Eliminar
ui-tactics-reset_board = Restablecer pizarra
ui-tactics-reset_board_tooltip = Restaurar los puntos del modo seleccionado y borrar los dibujos
ui-tactics-preset_needs_a_name = Primero ponle un nombre a la pizarra
ui-tactics-preset_needs_a_map = Primero elige un mapa para la pizarra
ui-tactics-preset_saved = { $name } guardada
ui-tactics-preset_save_failed = No se pudo guardar la pizarra: { $error }
ui-tactics-preset_load_failed = No se pudo abrir la pizarra: { $error }
ui-tactics-preset_delete_failed = No se pudo eliminar la pizarra: { $error }
ui-tactics-presets = Pizarras guardadas
ui-tactics-preset_open = Abrir
ui-tactics-clear_drawing = Borrar dibujo
ui-tactics-scan_replays = Obtener puntos de las repeticiones
ui-tactics-scan_replays_tooltip = Leer las repeticiones para obtener la disposición de puntos de captura de los modos en que se jugaron
ui-tactics-scan_needs_game_data = Primero carga una build del juego
ui-tactics-scan_failed = La lectura de las repeticiones se detuvo por un error interno: { $error }
ui-tactics-scan_running = Leyendo repeticiones...
ui-tactics-scan_progress = Leyendo repeticiones... { $read } / { $total }
ui-tactics-scan_done = { $total ->
    [one] Se leyó { $total } repetición
   *[other] Se leyeron { $total } repeticiones
} y { $added ->
    [one] se encontró { $added } disposición nueva
   *[other] se encontraron { $added } disposiciones nuevas
}
ui-tactics-session_boards_full = La sesión ya tiene { $limit ->
    [one] { $limit } pizarra abierta
   *[other] { $limit } pizarras abiertas
}, así que esta pizarra se queda en su mapa
ui-tactics-board_not_shared = La sesión ya tiene { $limit ->
    [one] { $limit } pizarra abierta
   *[other] { $limit } pizarras abiertas
}, así que esta pizarra no se compartirá hasta que se cierre una
ui-tactics-action_straight_arrow = Flecha recta
ui-tactics-action_turn_ship = Girar el barco que se está colocando
ui-tactics-action_ping = Marcar un punto en el mapa
ui-tactics-peer_board_closed = El participante cerró el tablero táctico compartido
ui-tactics-placing = Colocando { $ship }
ui-tactics-side_friendly = Aliado
ui-tactics-side_enemy = Enemigo
ui-tactics-ink_white = Tinta blanca
ui-tactics-ink_gray = Tinta gris
ui-tactics-ink_red = Tinta roja
ui-tactics-ink_orange = Tinta naranja
ui-tactics-ink_yellow = Tinta amarilla
ui-tactics-ink_green = Tinta verde
ui-tactics-ink_blue = Tinta azul
ui-tactics-ink_purple = Tinta morada
ui-tactics-ink_pink = Tinta rosa
ui-tactics-no_map_art = Esta build no incluye imagen para ese mapa
ui-tactics-ship_config = Configuración del barco
ui-tactics-hull = Casco
ui-tactics-hull_default = Predeterminado
ui-tactics-modifiers = Modificadores
ui-tactics-concealment_expert = Experto en ocultamiento
ui-tactics-gun_range_mod = Mod. de alcance de cañones
ui-tactics-secondary_range_mod = Mod. de alcance secundario
ui-tactics-ship_ranges = Círculos de alcance
ui-tactics-shape = Forma
ui-tactics-shape_size = Tamaño
ui-tactics-shape_size_km = Tamaño (km)
ui-tactics-shape_filled = Relleno
ui-tactics-shape_smaller = Reducir la forma
ui-tactics-shape_larger = Ampliar la forma

## ui.armor.outcome
ui-armor-outcome-penetration = Penetración
ui-armor-outcome-citadel = Ciudadela
ui-armor-outcome-ricochet = Rebote
ui-armor-outcome-shatter = Sin penetración
ui-armor-outcome-overpenetration = Sobrepenetración
ui-armor-outcome-underwater = Bajo el agua
ui-armor-outcome-unknown = No reconocido ({ $raw })
ui-armor-outcome-stopped = Detenido en el blindaje

## ui.armor.sim
ui-armor-sim-overmatch_rules_out_ricochet = Sobrecalibre, así que no hay rebote
ui-armor-sim-always_ricochet_band = Rebote, en el rango de rebote garantizado
ui-armor-sim-ricochet_angle_too_low = Rebote imposible, ángulo demasiado bajo

## ui.launcher
ui-launcher-rescan = Volver a buscar
ui-launcher-add_install = Agregar instalación...
ui-launcher-add_install_title = Directorio de instalación de World of Warships
ui-launcher-no_installs = No se encontraron instalaciones. Agrega una o instala el juego abajo.
ui-launcher-managed_by_steam = administrado por Steam
ui-launcher-checking_updates = buscando actualizaciones
ui-launcher-up_to_date = Actualizado
ui-launcher-update_available = Actualización disponible: { $parts }
ui-launcher-not_installed = no instalado: { $parts }
ui-launcher-check_failed = error al buscar actualizaciones: { $error }
ui-launcher-recheck = Volver a comprobar
ui-launcher-download = Descargar / Actualizar...
ui-launcher-download_title = Dónde instalar la build
ui-launcher-download_hint = Una instalación nueva ocupa decenas de GB; las actualizaciones delta aún no son compatibles, así que una parte modificada se vuelve a descargar completa.
ui-launcher-pause = Pausar
ui-launcher-cancel = Cancelar
ui-launcher-resume = Reanudar
ui-launcher-paused = Descarga pausada; se conservan los archivos preparados.
ui-launcher-installed = Instalado
ui-launcher-installed_skipped = Instalado ({ $count ->
    [one] { $count } parte delta omitida
   *[other] { $count } partes delta omitidas
}: aún no compatibles, descargadas pero no aplicadas)
ui-launcher-download_failed = Error en la descarga: { $error }
ui-launcher-update_in_place = Una actualización se instala en la carpeta de la propia instalación. Elige { $path } para actualizarla.
ui-launcher-cancelled = Descarga cancelada.
ui-launcher-launch_failed = Error al iniciar: { $error }
ui-launcher-use_for_toolkit = Usar para el toolkit
ui-launcher-install_heading = Instalar el juego
ui-launcher-install_hint = Una instalación nueva ocupa decenas de GB.
ui-launcher-install_title = Dónde instalar el juego
ui-launcher-install = Instalar...
ui-launcher-checking_version = comprobando la versión disponible
ui-launcher-version = versión { $version }
ui-launcher-version_unreported = versión del cliente no informada
ui-launcher-unavailable = no disponible: { $error }
ui-launcher-retry = Reintentar

## ui.launcher.account
ui-launcher-account-sign_in = Iniciar sesión
ui-launcher-account-add_title = Agregar cuenta
ui-launcher-account-again_title = Volver a iniciar sesión
ui-launcher-account-memory_only = Sesión iniciada solo para esta sesión. No se guarda, así que tendrás que iniciar sesión de nuevo después de reiniciar.
ui-launcher-account-password_note = Tu contraseña se envía solo a Wargaming y nunca se almacena.
ui-launcher-account-realm_fixed = Servidor: { $realm }
ui-launcher-account-email = Correo electrónico
ui-launcher-account-password = Contraseña
ui-launcher-account-code = Código de dos factores
ui-launcher-account-code_required = Se requiere el código de dos factores.
ui-launcher-account-use_backup_code = Usar código de respaldo
ui-launcher-account-submit_code = Enviar código
ui-launcher-account-captcha = Este inicio de sesión requiere un CAPTCHA, que este lanzador aún no puede mostrar. Inicia sesión una vez con el Wargaming Game Center oficial o en wargaming.net desde un navegador y vuelve a intentarlo.

## ui.launcher.sign_in_error
ui-launcher-sign_in_error-wrong_credentials = Correo electrónico o contraseña incorrectos.
ui-launcher-sign_in_error-two_factor_required = Esta cuenta requiere una aprobación de dos factores. Aprueba el inicio de sesión en Wargaming Auth o con el código enviado por correo y vuelve a iniciar sesión.
ui-launcher-sign_in_error-two_factor_invalid = El código de dos factores es incorrecto o venció. Ingresa un código nuevo.
ui-launcher-sign_in_error-captcha_required = Wargaming pide un CAPTCHA. Inicia sesión una vez en el Game Center oficial o en wargaming.net y vuelve a intentarlo.
ui-launcher-sign_in_error-rate_limited = Demasiados intentos de inicio de sesión. Espera unos minutos y vuelve a intentarlo.
ui-launcher-sign_in_error-account_banned = Esta cuenta está bloqueada.
ui-launcher-sign_in_error-network_unreachable = No se puede conectar con Wargaming. Revisa tu conexión a internet.
ui-launcher-sign_in_error-service_unavailable = El servicio de inicio de sesión de Wargaming no está disponible. Vuelve a intentarlo más tarde.
ui-launcher-sign_in_error-session_expired = La sesión guardada venció. Vuelve a iniciar sesión.
ui-launcher-sign_in_error-keyring_locked = El llavero del sistema está bloqueado. Desbloquéalo y vuelve a iniciar sesión.
ui-launcher-sign_in_error-not_saved = Sesión iniciada, pero no se pudo guardar. Tendrás que iniciar sesión de nuevo después de reiniciar.
ui-launcher-sign_in_error-unexpected = No se pudo iniciar sesión. El registro tiene los detalles.

## ui.launcher.realm
ui-launcher-realm-eu = Europa
ui-launcher-realm-na = Norteamérica
ui-launcher-realm-asia = Asia

## ui.launcher.runner
ui-launcher-runner-looking = Buscando Proton.
ui-launcher-runner-steam_proton = { $name } de Steam
ui-launcher-runner-umu = umu-run con { $name }
ui-launcher-runner-umu_default = umu-run con UMU-Proton
ui-launcher-runner-native = El juego se ejecuta de forma nativa.
ui-launcher-runner-first_run_prefix = El primer inicio crea un prefijo de Wine, lo que tarda unos segundos.
ui-launcher-runner-first_run_download = El primer inicio descarga UMU-Proton y un entorno de ejecución de Steam, unos 700 MB.
ui-launcher-runner-choose = Elegir una carpeta de Proton
ui-launcher-runner-automatic = Buscar automáticamente
ui-launcher-runner-detect = Buscar de nuevo
ui-launcher-runner-needed = Se necesita Proton para iniciar en Linux. Instala Steam con Proton, o umu-launcher.

## ui.replay.damage_share
ui-replay-damage_share-mode = Daño como parte del total del otro barco
ui-replay-damage_share-dealt = El { $pct } del daño que infligió { $ship } fue a { $other }.
ui-replay-damage_share-dealt_inverse = El { $pct } del daño que recibió { $other } vino de { $ship }.
ui-replay-damage_share-received = El { $pct } del daño que recibió { $ship } vino de { $other }.
ui-replay-damage_share-received_inverse = El { $pct } del daño que infligió { $other } fue a { $ship }.
ui-replay-damage_share-hold = Mantén { $key } para invertir.
ui-replay-damage_share-release = Suelta { $key } para volver.

## ui.reindex
ui-reindex-context = { $count ->
    [one] Forzar reindexado
   *[other] Forzar reindexado de { $count } repeticiones
}
ui-reindex-palette_by_version = Forzar reindexado de repeticiones: por versión
ui-reindex-palette_all = Forzar reindexado de repeticiones: todas
ui-reindex-versions_title = Forzar reindexado de repeticiones: por versión
ui-reindex-versions_placeholder = Filtrar versiones del juego...
ui-reindex-version_row = { $version } -- { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
}
ui-reindex-no_versions = Ninguna repetición de la lista indica una versión del juego
ui-reindex-confirm_title = Forzar reindexado de repeticiones
ui-reindex-confirm_ok = Reindexar
ui-reindex-confirm_count = { $count ->
    [one] { $count } repetición se leerá de nuevo y se reescribirá su entrada del índice.
   *[other] { $count } repeticiones se leerán de nuevo y se reescribirán sus entradas del índice.
}
ui-reindex-confirm_range = Jugadas del { $oldest } al { $newest }.
ui-reindex-confirm_undated = { $count ->
    [one] { $count } repetición por leer no tiene una fecha de batalla legible y no está en ese rango.
   *[other] { $count } repeticiones por leer no tienen una fecha de batalla legible y no están en ese rango.
}
ui-reindex-confirm_downloads = Primero se descargan los datos del juego de estas versiones:
ui-reindex-confirm_unobtainable = No se pueden obtener datos del juego para estas versiones, así que { $count ->
    [one] se omite su { $count } repetición:
   *[other] se omiten sus { $count } repeticiones:
}
ui-reindex-confirm_no_cache_dir = No hay ningún directorio de caché de datos del juego configurado, así que no se pueden descargar los datos del juego de estas versiones y { $count ->
    [one] se omite su { $count } repetición:
   *[other] se omiten sus { $count } repeticiones:
}
ui-reindex-confirm_no_build = { $count ->
    [one] { $count } repetición no indica build del juego y se omite.
   *[other] { $count } repeticiones no indican build del juego y se omiten.
}
ui-reindex-confirm_no_version = { $count ->
    [one] { $count } repetición no indica una versión del juego legible y se omite.
   *[other] { $count } repeticiones no indican una versión del juego legible y se omiten.
}
ui-reindex-build_row = { $version } (build { $build }): { $count ->
    [one] { $count } repetición
   *[other] { $count } repeticiones
}
ui-reindex-nothing_listed = La lista no contiene repeticiones que reindexar.
ui-reindex-nothing_readable = Ninguna de estas repeticiones se puede reindexar: no hay datos del juego disponibles para ellas ({ $count } omitidas).
ui-reindex-no_game_data = No se pueden leer repeticiones hasta que se configure el directorio del juego.
ui-reindex-busy_index = Ya hay una indexación en curso.
ui-reindex-busy_cache = Ya hay una tarea de datos del juego en curso. Vuelve a intentarlo cuando termine.
ui-reindex-planning = Comprobando qué datos del juego están disponibles...
ui-reindex-no_index = El índice de repeticiones no está abierto, así que no se reindexó nada.
ui-reindex-done = { $indexed ->
    [one] Se reindexó { $indexed } repetición
   *[other] Se reindexaron { $indexed } repeticiones
}; { $skipped ->
    [one] { $skipped } omitida
   *[other] { $skipped } omitidas
}, { $failed ->
    [one] { $failed } no se pudo leer
   *[other] { $failed } no se pudieron leer
}
ui-reindex-stopped = Reindexado detenido: { $indexed } reindexadas, { $skipped } omitidas, { $failed } no se pudieron leer
ui-reindex-stopped_before_reading = El reindexado se detuvo antes de leer ninguna repetición.

## ui.index_folder
ui-index_folder-tooltip = Indexar todas las repeticiones de esta lista que el índice de repeticiones aún no contiene
ui-index_folder-confirm_title = Indexar repeticiones
ui-index_folder-confirm_ok = Indexar
ui-index_folder-confirm_count = { $count ->
    [one] { $count } repetición de esta lista aún no está en el índice de repeticiones; se leerá y se agregará a él.
   *[other] { $count } repeticiones de esta lista aún no están en el índice de repeticiones; se leerán y se agregarán a él.
}
ui-index_folder-note_live = Las repeticiones indexadas se agregan al índice de repeticiones que leen Búsqueda y el Rastreador de jugadores.
ui-index_folder-note_folder = Las repeticiones indexadas se agregan al índice de repeticiones bajo la fuente propia de este directorio ({ $dir }). La Búsqueda y la lista de jugadores del Rastreador de jugadores las incluyen. La lista de clanes del Rastreador de jugadores solo lee las repeticiones propias del juego.
ui-index_folder-nothing_listed = Esta lista no contiene repeticiones que indexar.
ui-index_folder-nothing_missing = Todas las repeticiones de esta lista ya están indexadas.
ui-index_folder-unreadable_index = No se pudo leer el índice de repeticiones.
ui-index_folder-done = { $indexed ->
    [one] Se indexó { $indexed } repetición
   *[other] Se indexaron { $indexed } repeticiones
}; { $skipped ->
    [one] { $skipped } omitida
   *[other] { $skipped } omitidas
}, { $failed ->
    [one] { $failed } no se pudo leer
   *[other] { $failed } no se pudieron leer
}
ui-index_folder-stopped = Indexado detenido: { $indexed } indexadas, { $skipped } omitidas, { $failed } no se pudieron leer
ui-index_folder-stopped_before_reading = El indexado se detuvo antes de leer ninguna repetición.

## ui.replay_folders
ui-replay_folders-install = Juego
ui-replay_folders-watched = Vigilado: las repeticiones nuevas y modificadas aparecen aquí
ui-replay_folders-unwatched = No vigilado: usa Actualizar para volver a leerlo
ui-replay_folders-unseen = { $count ->
    [one] { $count } repetición nueva o modificada desde tu última visita
   *[other] { $count } repeticiones nuevas o modificadas desde tu última visita
}
ui-replay_folders-missing = Este directorio ya no existe: { $dir }
ui-replay_folders-missing_hint = Se abrirá aquí en cada inicio hasta que lo desfijes.
ui-replay_folders-pin = Fijar
ui-replay_folders-unpin = Desfijar
ui-replay_folders-refresh = Actualizar
ui-replay_folders-close = Cerrar
ui-replay_folders-pins_unreadable = No se pudieron leer los directorios de repeticiones fijados.
ui-replay_folders-game_data_available = Hay datos del juego disponibles para las repeticiones listadas.
ui-replay_folders-browse = Examinar...
ui-replay_folders-recent_title = Abrir directorio de repeticiones
ui-replay_folders-recent_placeholder = Filtrar directorios recientes...
ui-replay_folders-recent_missing = Este directorio ya no existe y se eliminó de la lista de recientes: { $dir }
ui-replay_folders-checking = Buscando { $dir }...
ui-replay_folders-indexing = Indexando { $dir }
ui-replay_folders-indexing_in_background = Este directorio todavía se está indexando
ui-replay_folders-search_while_indexing = Este directorio todavía se está indexando, así que los resultados aún no están completos. Vuelve a buscar cuando termine.
ui-replay_folders-source_failed = No se pueden indexar las repeticiones de este directorio: { $error }
ui-replay_folders-restart_watch = Reiniciar vigilancia
ui-replay_folders-watch_stopped = La vigilancia de { $folder } se detuvo: { $cause }.
ui-replay_folders-watch_restarting = Se reinicia en { $seconds } s (intento { $attempt } de { $attempts }).
ui-replay_folders-watch_gave_up = No se pudo reiniciar después de { $attempts ->
    [one] { $attempts } intento
   *[other] { $attempts } intentos
} y no se volverá a intentar.
ui-replay_folders-watch_restart_hint = Haz clic en el punto rojo o elige Reiniciar vigilancia en el menú de la pestaña para reiniciarla ahora.
ui-replay_folders-watch_resumed = La vigilancia de { $folder } se reanudó.
ui-replay_folders-watch_cause_backend = el sistema de archivos reportó un error: { $error }
ui-replay_folders-watch_cause_gone = el directorio se movió o se eliminó
ui-replay_folders-watch_cause_panicked = error interno: { $error }
ui-replay_folders-watch_cause_exited = la vigilancia terminó de forma inesperada
ui-replay_folders-dropped = Soltadas
ui-replay_folders-dropped_numbered = Soltadas { $number }
ui-replay_folders-dropped_count = { $count ->
    [one] { $count } repetición soltada
   *[other] { $count } repeticiones soltadas
}
ui-replay_folders-dropped_no_source = Las repeticiones soltadas se indexan con sus propios directorios. Abre un directorio para buscarlo o indexarlo.
ui-replay_folders-unreadable_replay = No se pudo leer: { $error }

## ui.models
ui-models-heading = Modelos
ui-models-loading = Cargando modelos...
ui-models-unavailable = Modelos no disponibles
ui-models-search = Buscar barcos y modelos...
ui-models-open = Abrir
ui-models-export = Exportar modelo
ui-models-copy_path = Copiar ruta del modelo
ui-models-path_copied = Se copió { $path }
ui-models-skin_replaces = Reemplaza a { $model } cuando { $exterior } está equipado
ui-models-geometry_absent = No está en tus archivos del juego
ui-models-geometry_none = Este modelo no tiene geometría
ui-models-hardpoints_tooltip = Mostrar puntos de anclaje
ui-models-common = Modelos comunes

## ui.models.group
ui-models-group-gameplay = Juego
ui-models-group-building = Edificios
ui-models-group-character = Personajes
ui-models-group-location = Escenarios
ui-models-group-port = Puertos
ui-models-group-style = Estilos
ui-models-group-other = Otros modelos

## ui.models.building
ui-models-building-weapon = Armas de edificios
ui-models-building-unassigned = Edificios sin asignar
ui-models-building-unspecified = Edificios sin tipo

## ui.models.misc
ui-models-misc-crane = Grúas
ui-models-misc-anchor = Anclas
ui-models-misc-deck_fitting = Herrajes de cubierta
ui-models-misc-instrument = Instrumentos
ui-models-misc-propeller = Hélices
ui-models-misc-searchlight = Reflectores
ui-models-misc-boat = Botes
ui-models-misc-flag = Banderas
ui-models-misc-insignia = Insignias
ui-models-misc-railing = Barandillas
ui-models-misc-hatch = Escotillas
ui-models-misc-ventilation = Ventilación
ui-models-misc-antenna = Antenas
ui-models-misc-weapon = Armas
ui-models-misc-stowage = Almacenamiento
ui-models-misc-other = Otros

## ui.models.variant
ui-models-variant-dead = Restos
ui-models-variant-skin = Aspecto

## ui.models.kind
ui-models-kind-ship = Barcos
ui-models-kind-gun = Cañones
ui-models-kind-director = Directores de tiro
ui-models-kind-finder = Telémetros
ui-models-kind-radar = Radares
ui-models-kind-catapult = Catapultas
ui-models-kind-aircraft = Aviones
ui-models-kind-projectile = Proyectiles
ui-models-kind-misc = Varios
ui-models-kind-cap = Puntos de captura
ui-models-kind-other = Otros

## ui.models.sub_kind
ui-models-sub_kind-battleship = Acorazados
ui-models-sub_kind-cruiser = Cruceros
ui-models-sub_kind-destroyer = Destructores
ui-models-sub_kind-aircraft_carrier = Portaaviones
ui-models-sub_kind-submarine = Submarinos
ui-models-sub_kind-auxiliary = Buques auxiliares
ui-models-sub_kind-main_battery = Batería principal
ui-models-sub_kind-secondary_battery = Batería secundaria
ui-models-sub_kind-anti_aircraft = Antiaéreos
ui-models-sub_kind-torpedo_tubes = Tubos lanzatorpedos
ui-models-sub_kind-depth_charge_launcher = Lanzacargas de profundidad
ui-models-sub_kind-missile_launcher = Lanzamisiles
ui-models-sub_kind-search_radar = Radares de búsqueda
ui-models-sub_kind-fire_control_radar = Radares de control de tiro
ui-models-sub_kind-fighter = Cazas
ui-models-sub_kind-bomber = Bombarderos
ui-models-sub_kind-dive_bomber = Bombarderos en picado
ui-models-sub_kind-scout = Exploradores
ui-models-sub_kind-torpedo = Torpedos
ui-models-sub_kind-bomb = Bombas
ui-models-sub_kind-rocket = Cohetes
ui-models-sub_kind-depth_charge = Cargas de profundidad
ui-models-sub_kind-mine = Minas
ui-models-sub_kind-missile = Misiles
ui-models-sub_kind-jato = Cohetes de despegue
ui-models-sub_kind-shell = Proyectiles de artillería

## ui.models.part
ui-models-part-hull = Casco
ui-models-part-main_battery = Batería principal
ui-models-part-secondaries = Secundarias
ui-models-part-anti_aircraft = AA
ui-models-part-torpedoes = Torpedos
ui-models-part-directors = Directores de tiro
ui-models-part-finders = Telémetros
ui-models-part-radars = Radares
ui-models-part-depth_charges = Cargas de profundidad
ui-models-part-aircraft = Aviones
ui-models-part-other = Otros
ui-models-part-misc = Varios

## ui.model_view
ui-model_view-thickness_from_building = Espesor de { $building }
ui-model_view-thickness_from = Grosor según { $ship } ({ $hp })
ui-model_view-thickness_unknown = Grosor desconocido: ningún barco monta este modelo
ui-model_view-thickness_other_ships = Otros barcos
ui-model_view-export_title = Exportar modelo
ui-model_view-export_tooltip = Exportar el modelo a un archivo GLB
ui-model_view-part_model = Modelo: { $model }
ui-model_view-part_hardpoint = Punto de anclaje: { $hardpoint }

## ui.model_view.part_group
ui-model_view-part_group-hull = Casco
ui-model_view-part_group-main_battery = Batería principal
ui-model_view-part_group-secondary_battery = Secundarias
ui-model_view-part_group-aa_guns = AA
ui-model_view-part_group-torpedoes = Torpedos
ui-model_view-part_group-depth_charges = Cargas de profundidad
ui-model_view-part_group-fire_control = Control de tiro
ui-model_view-part_group-radar = Radares
ui-model_view-part_group-missiles = Lanzamisiles
ui-model_view-part_group-decorations = Decoraciones
ui-model_view-part_group-misc = Varios
ui-model_view-part_group-armor = Blindaje
ui-model_view-part_group-other = Otros

## ui.scene_problem
ui-scene_problem-cannot_show = No se puede mostrar { $name }
ui-scene_problem-geometry_absent = La geometría de este modelo no está en tus archivos del juego.
ui-scene_problem-model_unreadable = No se pudieron leer los datos de este modelo. El registro tiene los detalles.
ui-scene_problem-ship_unreadable = No se pudieron leer los datos de este barco. El registro tiene los detalles.
ui-scene_problem-no_meshes = Este modelo no tiene mallas.
ui-scene_problem-no_meshes_at_lod = Este modelo no tiene mallas en el nivel de detalle elegido.
ui-scene_problem-no_visible_surface = Este modelo no tiene ninguna superficie visible para dibujar.
ui-scene_problem-section_stand_in = Esta sección del casco no tiene geometría propia. El barco dibuja esta parte del casco en otra sección.

## ui.armor.option_tabs
ui-armor-option_tabs-label = Pestañas de opciones
ui-armor-option_tabs-ship = Barco
ui-armor-option_tabs-layers = Capas
ui-armor-option_tabs-analysis = Análisis
ui-armor-option_tabs-configuration = Configuración
ui-armor-option_tabs-hull_parts = Partes del casco
ui-armor-option_tabs-tab_matches = { $tab }, { $count } coincidencias
ui-armor-option_tabs-empty = Nada en esta pestaña se aplica al modelo mostrado.
ui-armor-option_tabs-no_choices = Este modelo no tiene casco, módulo, camuflaje ni nivel de detalle que elegir.

## ui.armor.hidden_ship
ui-armor-hidden_ship-clan_rental = Renta de clan
ui-armor-hidden_ship-other_class = No es una clase de barco

## ui.armor.textures
ui-armor-textures-title = Texturas
ui-armor-textures-hint = El juego lee un archivo dentro de la carpeta res_mods de la build en lugar del archivo empaquetado en la misma ruta. Haz clic derecho en una textura para copiar esa ruta.
ui-armor-textures-under_pointer = Bajo el puntero: { $material }
ui-armor-textures-reading = Leyendo texturas...
ui-armor-textures-summary = { $materials ->
    [one] { $materials } material
   *[other] { $materials } materiales
}, { $textures ->
    [one] { $textures } textura
   *[other] { $textures } texturas
}
ui-armor-textures-no_material = Sin material
ui-armor-textures-unresolved = La ruta no está en assets.bin
ui-armor-textures-absent = No está en los paquetes instalados
ui-armor-textures-unreadable = No se pudo leer el encabezado DDS
ui-armor-textures-unknown_format = Formato no reconocido
ui-armor-textures-details = { $format }, { $size }, { $count ->
    [one] { $count } archivo
   *[other] { $count } archivos
}, { $bytes }
ui-armor-textures-role_albedo = Albedo
ui-armor-textures-role_normal = Normales
ui-armor-textures-role_metal_gloss = Metal-brillo
ui-armor-textures-role_ambient_occlusion = Oclusión ambiental
ui-armor-textures-role_detail = Detalle
ui-armor-textures-role_name_matched = Albedo, encontrado por nombre de archivo
ui-armor-textures-copy_path = Copiar ruta
ui-armor-textures-copy_overrides = { $count ->
    [one] Copiar ruta de res_mods
   *[other] Copiar { $count } rutas de res_mods
}
ui-armor-textures-paths_copied = { $count ->
    [one] Se copió { $count } ruta
   *[other] Se copiaron { $count } rutas
}
ui-armor-textures-no_build = Los datos del juego no se han cargado, así que no se conoce la carpeta de mods de la build.
ui-armor-textures-show_in_unpacker = Mostrar en el desempaquetador de recursos
ui-armor-textures-show_textures = Mostrar texturas
ui-armor-textures-extract = Extraer archivos...
ui-armor-textures-extract_title = Extraer archivos de texturas en
ui-armor-textures-extracting = Extrayendo archivos de texturas...
ui-armor-textures-extracted = { $count ->
    [one] Se extrajo { $count } archivo
   *[other] Se extrajeron { $count } archivos
} en { $folder }
ui-armor-textures-extract_failed = No se pudieron extraer los archivos de texturas: { $reason }
ui-armor-textures-replace_title = ¿Reemplazar archivos existentes?
ui-armor-textures-replace_description = { $count ->
    [one] { $count } de estos archivos ya está en { $folder }. Al extraer se reemplazará.
   *[other] { $count } de estos archivos ya están en { $folder }. Al extraer se reemplazarán.
}
ui-armor-textures-replace = Reemplazar

## ui.settings.mcp
ui-settings-mcp-enabled = Activar servidor MCP
ui-settings-mcp-enabled_description = Ofrece repeticiones y datos del juego a asistentes de IA mediante MCP. Muestra un control en la barra de estado.
ui-settings-mcp-start_on_launch = Iniciar con el programa
ui-settings-mcp-start_on_launch_description = Inicia el servidor al abrir WoWs Toolkit.
ui-settings-mcp-bind_address = Dirección de escucha
ui-settings-mcp-bind_address_description = Dirección IP de loopback en la que escucha el servidor, como 127.0.0.1 o ::1. Solo esta computadora puede acceder al servidor.
ui-settings-mcp-port = Puerto
ui-settings-mcp-port_description = Puerto TCP en el que escuchar. Se elige al azar la primera vez y se conserva.
ui-settings-mcp-port_unset = Se elige al activarlo por primera vez
ui-settings-mcp-address_not_loopback = { $input } no es una dirección de loopback. El servidor solo escucha en esta computadora, por ejemplo en 127.0.0.1.
ui-settings-mcp-address_invalid = { $input } no es una dirección IP
ui-settings-mcp-port_invalid = { $input } no es un puerto de 1 a 65535
ui-settings-mcp-port_in_use = Otro programa usa este puerto. Elige otro puerto.

## ui.mcp
ui-mcp-started = Servidor MCP activo en { $url }
ui-mcp-copy_url = Copiar URL
ui-mcp-start_failed = No se puede iniciar el servidor MCP: { $reason }
ui-mcp-port_in_use = el puerto { $port } en { $address } lo usa otro programa
ui-mcp-no_watchdog = el supervisor de tareas en segundo plano no está en marcha
ui-mcp-status_running = Servidor MCP activo en { $url }. Haz clic para detenerlo.
ui-mcp-status_starting = Iniciando servidor MCP en { $address }
ui-mcp-status_failed = El servidor MCP no pudo iniciarse. Haz clic para reintentar.
ui-mcp-status_stopped = Servidor MCP detenido. Haz clic para iniciarlo.

## ui.settings.local_api
ui-settings-local_api-enabled = Activar API local
ui-settings-local_api-enabled_description = Ofrece la partida actual, detalles de barcos, traducciones del juego y repeticiones indexadas a programas de este equipo por HTTP y WebSocket. Se inicia con el programa mientras esté activada.
ui-settings-local_api-port = Puerto
ui-settings-local_api-port_description = Puerto TCP en el que escuchar. Solo este equipo puede acceder a la API.
ui-settings-local_api-docs = Documentación de la API
ui-settings-local_api-docs_description = Endpoints, formatos de mensaje y ejemplos.

## ui.local_api
ui-local_api-started = API local en ejecución en { $url }
ui-local_api-start_failed = No se puede iniciar la API local: { $reason }

## ui.launcher.opt_in
ui-launcher-opt_in-setting = Activar el lanzador del juego
ui-launcher-opt_in-description = Juega World of Warships desde Toolkit en Linux, con la sesión iniciada en tu cuenta de Wargaming.
ui-launcher-opt_in-title = ¿Activar el lanzador del juego?
ui-launcher-opt_in-notice_account = Al usar la función de lanzador, reconoces que esta función no es un escenario compatible con el desarrollador del juego. Estás ingresando tu contraseña directamente en esta aplicación, la cual, si no confías en ella, podría usarse para robar tu cuenta (aunque el desarrollador de la aplicación no desea hacerlo).
ui-launcher-opt_in-notice_reports = Además, reconoces que, si usas esta función, no reportarás al desarrollador del juego errores gráficos o de confiabilidad, a menos que realmente creas que se trata de un problema multiplataforma que NO afecta SOLO a Linux.
ui-launcher-opt_in-continue = Continuar
ui-launcher-opt_in-cancel = Cancelar

## ui.launcher.keyring
ui-launcher-keyring-unencrypted = Tu sesión se guarda sin cifrar en la carpeta de datos de la app porque no hay ningún proveedor de Secret Service (como GNOME Keyring, KeePassXC o KDE Wallet) disponible.
ui-launcher-keyring-how = Cómo mantenerla cifrada
ui-launcher-keyring-how_detail = Instala e inicia un proveedor de Secret Service como GNOME Keyring, KeePassXC o KDE Wallet y reinicia Toolkit. Las sesiones guardadas se pasan a él.
ui-launcher-keyring-unlock_hint = Es posible que el llavero del sistema pida desbloquearse para que Toolkit pueda leer tu sesión guardada.

## ui.launcher.play
ui-launcher-play-play = Jugar
ui-launcher-play-play_through_steam = Jugar a través de Steam
ui-launcher-play-set_up_game = Configurar el juego
ui-launcher-play-set_up_runner = Configurar Proton
ui-launcher-play-sign_in_again = Volver a iniciar sesión
ui-launcher-play-update = Actualizar { $size }
ui-launcher-play-updating = Actualizando { $percent }%
ui-launcher-play-updating_unknown = Actualizando
ui-launcher-play-paused = En pausa
ui-launcher-play-starting = Iniciando...
ui-launcher-play-running = En ejecución
ui-launcher-play-in_battle = En batalla
ui-launcher-play-menu = Cuentas y opciones del juego

## ui.launcher.popover
ui-launcher-popover-game = World of Warships
ui-launcher-popover-no_install = No hay ninguna instalación del juego configurada.
ui-launcher-popover-update_available = Actualización disponible
ui-launcher-popover-check_failed = No se pudieron buscar actualizaciones
ui-launcher-popover-accounts = Cuentas
ui-launcher-popover-no_accounts = Aún no hay cuentas. Agrega una para jugar con la sesión iniciada.
ui-launcher-popover-close_to_switch = Cierra el juego para cambiar de cuenta.
ui-launcher-popover-default = Predeterminada
ui-launcher-popover-ready = Lista
ui-launcher-popover-restoring = Verificando...
ui-launcher-popover-not_saved = No guardada
ui-launcher-popover-unencrypted = Guardada sin cifrar
ui-launcher-popover-keyring_locked = Llavero bloqueado: desbloquéalo para restaurar las sesiones guardadas
ui-launcher-popover-forget = Quitar
ui-launcher-popover-sign_out = Cerrar sesión
ui-launcher-popover-expires_in = Vence en { $duration }
ui-launcher-popover-expired = Sesión vencida
ui-launcher-popover-expiry_unknown = Vencimiento desconocido
ui-launcher-popover-make_default = Establecer como predeterminada
ui-launcher-popover-account_actions = Acciones de cuenta
ui-launcher-popover-play_anyway = Jugar de todos modos
ui-launcher-popover-play_safe_mode = Jugar en modo seguro
ui-launcher-popover-add_account = Agregar cuenta...
ui-launcher-popover-game_settings = Configuración del juego...
ui-launcher-popover-installs = Instalaciones y configuración...
ui-launcher-popover-open_replay = Abrir repetición en el juego...

## ui.launcher.palette
ui-launcher-palette-play = Jugar
ui-launcher-palette-play_as = Jugar como { $nickname } ({ $realm })
ui-launcher-palette-game_settings = Configuración del juego
ui-launcher-palette-add_account = Agregar cuenta
ui-launcher-palette-update = Actualizar World of Warships
ui-launcher-palette-open_replay = Abrir repetición en el juego

## ui.launcher.installs
ui-launcher-installs-toolkit = Directorio del juego de Toolkit
ui-launcher-installs-played = La cuenta predeterminada juega con esta
ui-launcher-installs-play_from = Jugar desde aquí
ui-launcher-installs-update = Actualizar

## ui.launcher.wgc_login
ui-launcher-wgc_login-label = Usar el inicio de sesión de Wargaming
ui-launcher-wgc_login-about = Ejecuta esta instalación de Steam con el inicio de sesión de Toolkit en lugar de Steam. La configuración y las repeticiones se guardan aparte de las ejecuciones con Steam. La billetera de Steam, los logros y el tiempo de juego no funcionan en este modo.
ui-launcher-wgc_login-steam_accounts = Las cuentas creadas a través de Steam necesitan un correo electrónico y una contraseña. Agrégalos primero en la Administración de cuenta de Wargaming.
ui-launcher-wgc_login-steam_accounts_link = Cómo agregar un correo electrónico y una contraseña
ui-launcher-wgc_login-ready = Archivos de Game Center listos
ui-launcher-wgc_login-fetchable = Al activar esta opción se descargan los archivos de Game Center de WG para este build ({ $size }).
ui-launcher-wgc_login-downloading = Descargando los archivos de Game Center: { $percent }%
ui-launcher-wgc_login-downloading_unknown = Descargando los archivos de Game Center
ui-launcher-wgc_login-checking = Buscando los archivos de Game Center de este build...
ui-launcher-wgc_login-needs_sign_in = Primero agrega una cuenta de Wargaming a Toolkit.
ui-launcher-wgc_login-unavailable = No disponible para este build: { $error }

## ui.launcher.replay
ui-launcher-replay-no_install = Ninguna instalación tiene el build { $build } del juego. Conserva o instala una copia de ese build para ver esta repetición.

## ui.launcher.setup
ui-launcher-setup-title = Configurar World of Warships
ui-launcher-setup-game = Juego
ui-launcher-setup-proton = Proton
ui-launcher-setup-accounts = Cuentas
ui-launcher-setup-replays = Repeticiones
ui-launcher-setup-game_question = ¿Qué copia del juego debe usar Toolkit?
ui-launcher-setup-none_found = No se encontró ninguna instalación en esta computadora.
ui-launcher-setup-choose_folder = Elegir una carpeta...
ui-launcher-setup-install_new = Instalar una copia nueva...
ui-launcher-setup-proton_explain = En Linux el juego se ejecuta mediante Proton: el de Steam si Steam está instalado, si no, umu-run.
ui-launcher-setup-proton_ready = Se encontró Proton.
ui-launcher-setup-accounts_explain = Inicia sesión en las cuentas de Wargaming con las que juegas. Jugar inicia el juego con la cuenta predeterminada.
ui-launcher-setup-replays_explain = El juego elimina sus repeticiones más antiguas cuando llega a esta cantidad.
ui-launcher-setup-skip = Omitir configuración
ui-launcher-setup-back = Atrás
ui-launcher-setup-next = Siguiente
ui-launcher-setup-done = Listo

## ui.launcher.game_settings
ui-launcher-game_settings-title = Configuración del juego
ui-launcher-game_settings-build = build { $build }
ui-launcher-game_settings-display = Pantalla
ui-launcher-game_settings-graphics = Gráficos
ui-launcher-game_settings-sound = Sonido
ui-launcher-game_settings-replays = Repeticiones
ui-launcher-game_settings-locked = El juego está en ejecución. Reescribe estos archivos al cerrarse, así que son de solo lectura hasta entonces.
ui-launcher-game_settings-footer = Se escribe en los archivos de preferencias del juego. Se conserva una copia de seguridad.
ui-launcher-game_settings-cancel = Cancelar
ui-launcher-game_settings-save = Guardar
ui-launcher-game_settings-saved = Configuración del juego guardada.
ui-launcher-game_settings-no_install = No hay ninguna instalación del juego configurada.
ui-launcher-game_settings-window_mode = Modo de ventana
ui-launcher-game_settings-windowed = En ventana
ui-launcher-game_settings-borderless = Sin bordes
ui-launcher-game_settings-fullscreen = Pantalla completa
ui-launcher-game_settings-monitor = Monitor
ui-launcher-game_settings-monitor_name = Nombre del monitor
ui-launcher-game_settings-resolution = Resolución en pantalla completa
ui-launcher-game_settings-width = Ancho
ui-launcher-game_settings-height = Alto
ui-launcher-game_settings-refresh = Frecuencia de actualización
ui-launcher-game_settings-display_rate = Frecuencia de pantalla
ui-launcher-game_settings-vsync = Sincronización vertical
ui-launcher-game_settings-ui_scale = Escala de la interfaz
ui-launcher-game_settings-battle_fps = Límite de cuadros por segundo en batalla
ui-launcher-game_settings-port_fps = Límite de cuadros por segundo en puerto
ui-launcher-game_settings-unlimited = Ilimitado
ui-launcher-game_settings-skip_intro = Omitir video de introducción
ui-launcher-game_settings-master = Volumen general
ui-launcher-game_settings-music_port = Música en puerto
ui-launcher-game_settings-music_battle = Música en batalla
ui-launcher-game_settings-preset = Preajuste
ui-launcher-game_settings-antialiasing = Antialiasing
ui-launcher-game_settings-textures = Calidad de texturas
ui-launcher-game_settings-filtering = Filtrado de texturas
ui-launcher-game_settings-shadows = Calidad de sombras
ui-launcher-game_settings-graphics_note = Cambia los gráficos en el juego. El juego los verifica según tu hardware.
ui-launcher-game_settings-replays_kept = Repeticiones a conservar
ui-launcher-game_settings-replays_kept_zero = Conserva al menos una repetición.
ui-launcher-game_settings-versioned = Ordenar repeticiones por versión del juego
ui-launcher-game_settings-replays_note = Se escribe en res_mods de este build. El modo seguro no lo usa.
ui-launcher-game_settings-absent = No configurado en los archivos del juego
ui-launcher-game_settings-unrecognized = Valor desconocido: { $value }
ui-launcher-game_settings-not_a_number = { $field }: ingresa un número.

## ui.settings.launcher
ui-settings-launcher-installs = Instalaciones del juego
ui-settings-launcher-installs_description = Las instalaciones del juego que el lanzador inicia y actualiza.
ui-settings-launcher-runner = Proton (Linux)
ui-settings-launcher-runner_description = Cómo se ejecuta el juego en Linux. Proton Experimental o el Proton más reciente de Steam se encuentra automáticamente; si no, umu-run.
ui-settings-launcher-launch_args = Argumentos de inicio
ui-settings-launcher-launch_args_description = Argumentos de línea de comandos adicionales para el juego, uno por línea.
ui-settings-launcher-environment = Entorno
ui-settings-launcher-environment_description = Variables de entorno para el juego, KEY=VALUE, una por línea.
ui-settings-launcher-safe_mode_args = Argumentos del modo seguro
ui-settings-launcher-safe_mode_args_description = Argumentos que se agregan al jugar en modo seguro, uno por línea.
