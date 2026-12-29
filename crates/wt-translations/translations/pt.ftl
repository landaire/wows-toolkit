# You are encouraged to suggest edits to this file on GitHub by either filing
# an issue, editing the file directly and creating a pull request, or just
# mentioning it in the Discord.
## meta
meta-language_name = Português

## dialog
dialog-continue_in_english = Continuar em inglês
dialog-continue_in_language = Continuar em português
dialog-select_language = Selecionar idioma
dialog-machine_translation_warning = A maioria das traduções foi gerada por máquina e pode conter imprecisões.

## ui.tabs
ui-tabs-unpacker = Desempacotador de recursos
ui-tabs-settings = Definições
ui-tabs-replay_parser = Inspetor de replays
ui-tabs-player_tracker = Rastreador de jogadores
ui-tabs-armor_viewer = Visualizador de blindagem
ui-tabs-model_viewer = Visualizador de modelos
ui-tabs-stats = Estatísticas
ui-tabs-directory_stats = Estatísticas de { $dir }
ui-tabs-close_directory_stats = Fechar estatísticas do diretório
ui-tabs-search_stats = Estatísticas: { $query }
ui-tabs-close_search_stats = Fechar estatísticas da pesquisa
ui-tabs-search = Pesquisa
ui-tabs-search_these_replays_unavailable = Estes replays ainda não foram indexados
ui-tabs-zoom_in_panel = Aumentar zoom
ui-tabs-zoom_out_panel = Diminuir zoom
ui-tabs-close_panel = Fechar
ui-tabs-close_tab = Fechar
ui-tabs-close_other_tabs = Fechar outros
ui-tabs-close_tabs_to_the_right = Fechar à direita

## ui.buttons
ui-buttons-yes = Sim
ui-buttons-no = Não
ui-buttons-send_replays = Enviar replays
ui-buttons-send_build_data = Enviar apenas dados de builds
ui-buttons-send_nothing = Não enviar nada
ui-buttons-switch_to_replays = Mudar para replays
ui-buttons-keep_current = Manter definição atual
ui-buttons-stop = Parar
ui-buttons-copy = Copiar
ui-buttons-cancel = Cancelar
ui-buttons-continue_ = Continuar
ui-buttons-install_update = Instalar atualização
ui-buttons-view_release = Ver lançamento
ui-buttons-clear_settings = Limpar definições
ui-buttons-more_options = Mais opções
ui-buttons-create_issue = Criar issue
ui-buttons-discord = Discord
ui-buttons-github = GitHub
ui-buttons-view_github = Ver projeto no GitHub
ui-buttons-choose = Escolher...
ui-buttons-reset = Repor
ui-buttons-clear = Limpar
ui-buttons-select_all = Selecionar tudo
ui-buttons-download = Transferir
ui-buttons-retry = Tentar novamente

## ui.menu
ui-menu-file = Ficheiro
ui-menu-check_updates = Verificar atualizações
ui-menu-about = Sobre
ui-menu-quit = Sair

## ui.windows
ui-windows-build_consent = Consentimento de recolha de builds
ui-windows-replay_migration = Mudar para partilha de replays
ui-windows-crash_detected = Falha da aplicação detetada
ui-windows-update_available = Atualização disponível
ui-windows-network_warning = Aviso de rede
ui-windows-download_game_data = Transferir dados do jogo
ui-windows-error = Erro
ui-windows-software_encode = Sem codificador de vídeo por GPU
ui-windows-about = Sobre
ui-windows-tactics_board = Quadro tático
ui-windows-minimize = Minimizar
ui-windows-maximize = Maximizar
ui-windows-restore = Restaurar
ui-windows-close = Fechar

## ui.dialogs
ui-dialogs-build_consent_message = Gostaria de enviar informações de builds de jogadores de batalhas classificatórias e aleatórias ao programador? Esta recolha de dados ajuda a comunidade a analisar builds de jogadores em massa. Pode cancelar a qualquer momento nas definições.
ui-dialogs-replay_migration_message = O Toolkit já consegue partilhar replays completos, o que permite uma análise de emparelhamento muito mais rica do que apenas os dados de builds. As batalhas em que joga com um navio de teste não são partilhadas. Deseja mudar para a partilha de replays em bruto?
ui-dialogs-crash_message = Parece que o WoWs Toolkit teve uma falha na última vez que foi executado. Se desejar reportar este problema, publique uma issue no GitHub ou junte-se ao servidor do Discord e forneça as informações abaixo.
ui-dialogs-crash_clear_settings = Se por alguma razão os dados persistidos pela aplicação puderem ser responsáveis, pode tentar limpar as definições premindo o botão abaixo. Isto limpará todas as definições. Os jogadores rastreados são mantidos. Os seus replays e dados do WoWs estarão seguros.
ui-dialogs-update_message = A versão { $tag } do WoWs Toolkit está disponível
ui-dialogs-update_notes = Notas de versão
ui-dialogs-update_asset_pending = A transferência para Windows ainda não está disponível. Consulte a versão para ver o estado da compilação.
ui-dialogs-update_windows_only = Atualização disponível, mas apenas o Windows é suportado de momento.
ui-dialogs-p2p_warning = As sessões colaborativas utilizam rede P2P. Outros utilizadores na sessão podem ver o seu endereço IP.
ui-dialogs-software_encode_message = Não foi encontrado nenhum codificador de vídeo por GPU compatível, pelo que esta exportação será codificada por software. Isto é muito mais lento e uma batalha longa pode demorar vários minutos.
ui-dialogs-download_game_data_intro = Alguns replays precisam de dados do jogo que não estão instalados. Escolha as builds a transferir.
ui-dialogs-download_build_row = Versão { $version } (build { $build })
ui-dialogs-download_replays_needing = necessária para { $count ->
    [one] { $count } replay
   *[other] { $count } replays
}
ui-dialogs-download_availability_exact = publicada
ui-dialogs-download_availability_nearest = sem correspondência exata, a mais próxima é { $version } (build { $build })
ui-dialogs-download_availability_unpublished = nunca publicada
ui-dialogs-download_availability_unreachable = publicada, mas não foi possível ler a lista de ficheiros
ui-dialogs-download_plan_pending = A determinar o que é preciso obter...
ui-dialogs-download_objects_to_fetch = Objetos a obter para as builds selecionadas: { $count }
ui-dialogs-download_plan_failed = Não foi possível determinar o que é preciso obter
ui-dialogs-download_plan_no_cache_dir = Não está definido nenhum diretório de cache de dados do jogo. Escolha um nas Definições e tente novamente.
ui-dialogs-file_dialog_failed = Não foi possível abrir a caixa de diálogo de ficheiros: { $reason }

## ui.labels
ui-labels-error_occurred = Ocorreu um erro:
ui-labels-made_by = Feito por landaire.
ui-labels-credits = Agradecimentos a Trackpad, TTaro, lkolbly pelas suas contribuições.
ui-labels-pr_credits = Dados e fórmula de cálculo do rating pessoal (PR) fornecidos por WoWs Numbers.
ui-labels-suppress_warning = Não mostrar novamente
ui-labels-more_info = Mais informações
ui-labels-app_version = Versão { $version }
ui-labels-project_license = O WoWs Toolkit é distribuído sob a licença { $license }.
ui-labels-third_party_notices = Avisos de terceiros
ui-labels-notices_search_hint = Pesquisar avisos
ui-labels-no_matching_notices = Nenhum aviso corresponde à pesquisa.

## ui.messages
ui-messages-bug_report_info_copied = Informações para o relatório de erro copiadas.
ui-messages-update_downloading = A transferir a atualização: { $read } de { $total }
ui-messages-update_downloading_unknown = A transferir a atualização: { $read } até agora
ui-messages-app_up_to_date = Aplicação atualizada
ui-messages-checking_app_updates = A procurar atualizações da aplicação...
ui-messages-update_starting = A transferir a atualização...
ui-messages-update_check_failed = Falha ao verificar atualizações da aplicação
ui-messages-game_data_loaded = Dados do jogo carregados com sucesso
ui-messages-no_replays_detected = Nenhum replay detetado. O seu diretório do WoWs está configurado corretamente?
ui-messages-game_data_builds_downloaded = Dados do jogo transferidos para { $count ->
    [one] { $count } build
   *[other] { $count } builds
}
ui-messages-game_data_download_failed = Não foi possível transferir os dados do jogo
ui-messages-game_data_up_to_date = Os dados do jogo estão atualizados
ui-messages-game_data_updates_available = { $count ->
    [one] { $count } build em cache tem dados mais recentes disponíveis
   *[other] { $count } builds em cache têm dados mais recentes disponíveis
}
ui-messages-game_data_cache_valid = A cache de dados do jogo é válida e corresponde ao repositório remoto
ui-messages-game_data_cache_invalid = { $count ->
    [one] { $count } build em cache está desatualizada ou corrompida
   *[other] { $count } builds em cache estão desatualizadas ou corrompidas
}
ui-messages-replay_load_failed = Falha ao carregar o replay
ui-messages-twitch_token_invalid = O token do Twitch é inválido ou expirou. Atualize-o nas Definições.
ui-messages-wows_dir_invalid = O diretório do World of Warships não é válido. Verifique o caminho nas Definições.
ui-messages-graphics_fallback = A janela não foi desenhada num arranque anterior, por isso é o processador que a desenha em vez da placa gráfica. Pode ser mais lento.
ui-messages-graphics_fallback_retry = Usar a placa gráfica no próximo arranque
ui-messages-replay_spam_protection = Desligado: o anfitrião está a abrir replays demasiado rápido
ui-messages-wows_dir_not_set = O diretório do World of Warships não está definido
ui-messages-constants_version_mismatch =
    A versão do ficheiro de mapeamento de dados de replay não corresponde à versão do jogo.
    Os resultados pós-batalha podem não ser precisos. Aguarde enquanto os responsáveis do projeto atualizam o mapeamento no servidor.
ui-messages-session_started = Sessão iniciada
ui-messages-user_joined = { $name } entrou
ui-messages-user_timeout = { $name } expirou por inatividade
ui-messages-user_left = { $name } saiu
ui-messages-session_ended = Sessão terminada
ui-messages-session_error = Erro de sessão: { $msg }
ui-messages-connected_to_session = Ligado à sessão
ui-messages-host_opened_replay = O anfitrião abriu um replay: { $name }
ui-messages-host_closed_replay = O anfitrião fechou um replay
ui-messages-session_rejected = Sessão rejeitada: { $reason }
ui-messages-drop_not_a_replay = Isso não é um ficheiro de replay
ui-messages-drop_not_replays = Estes ficheiros não são replays
ui-messages-drop_skipped = { $count ->
    [one] { $count } ficheiro largado foi ignorado por não ser um replay nem uma pasta
   *[other] { $count } ficheiros largados foram ignorados por não serem replays nem pastas
}
ui-messages-log_copied = Copiados { $bytes } KB de { $file } para a área de transferência
ui-messages-log_copy_failed = Não foi possível ler um ficheiro de log: { $error }
ui-messages-log_not_found = Nenhum ficheiro de log encontrado em { $dir }

## stat
stat-damage = Dano
stat-spotting_damage = Dano de avistamento
stat-frags = Abates
stat-raw_xp = XP bruto
stat-base_xp = XP base
stat-win_rate = Taxa de vitória
stat-personal_rating = Rating pessoal
stat-match_contribution = Contribuição na batalha
stat-capture_points = Pontos de captura
stat-planes_shot_down = Aviões abatidos
stat-anti_air_damage = Dano antiaéreo
stat-survival_rate = Taxa de sobrevivência
stat-torpedoes_spotted = Torpedos detetados
stat-avg_pr = PR médio
stat-avg_prefix = Méd. { $name }
stat-net_credits = Créditos líquidos
stat-gross_credits = Créditos obtidos
stat-battle_cost = Custo da batalha
stat-base_credits = Créditos base
stat-ship_xp = XP do navio
stat-free_xp = XP livre
stat-commander_xp = XP de comandante

## chart
chart-combined = Combinado
chart-combined_suffix = (Combinado)
chart-rolling_average_suffix = (Média móvel)

## confirm
confirm-open_in_game = Isto irá iniciar o World of Warships. Continuar?
confirm-clear_all_session_stats = Isto irá limpar todas as estatísticas de sessão. Continuar?
confirm-set_as_session_stats = Isto irá substituir as suas estatísticas de sessão atuais. Continuar?

## error
error-file_watcher_creation = Falha ao criar observador de ficheiros: { $error }
error-replay_dir_watch = Falha ao monitorizar diretório de replays: { $error }

## ui.settings.app
ui-settings-app-check_for_updates = Verificar atualizações ao iniciar
ui-settings-app-enable_logging = Ativar registo de logs (entra em vigor ao reiniciar)
ui-settings-app-enable_logging_tooltip = Gravar logs de depuração num ficheiro no diretório de dados da aplicação. Útil para resolução de problemas.
ui-settings-app-data_sharing_mode = Partilha de dados (batalhas classificatórias e aleatórias)
ui-settings-app-theme = Tema
ui-settings-app-theme_system = Sistema
ui-settings-app-theme_dark = Escuro
ui-settings-app-theme_light = Claro
ui-settings-app-code_integrity = Bloquear código não assinado (entra em vigor ao reiniciar)
ui-settings-app-code_integrity_tooltip = Recusa carregar código que não tenha sido assinado pela Microsoft, o que mantém sobreposições, ferramentas de captura e utilitários de áudio fora desta aplicação. Estes são uma causa frequente de falhas e bloqueios durante a renderização. Os controladores gráficos são assinados através do Windows e continuam a funcionar. Isto não pode ser desativado depois de a sessão ter começado, pelo que qualquer alteração só se aplica no arranque seguinte. Automático ignora esta opção quando tem instalado um método de introdução de texto de terceiros, que de outra forma seria bloqueado. Note que as restantes proteções permanecem ativas independentemente desta definição; execute com --no-hardening para as desativar todas.
ui-settings-app-code_integrity_automatic = Automático
ui-settings-app-code_integrity_always = Sempre
ui-settings-app-code_integrity_never = Nunca
ui-settings-app-language = Idioma
ui-settings-app-open_data_dir_tooltip = Abrir a pasta de dados da aplicação (definições, logs, dados em cache) no seu gestor de ficheiros.
ui-settings-app-proxy_url = Proxy HTTP
ui-settings-app-proxy_url_hint_live = anfitrião:porta, ou deixe vazio para usar as definições de proxy do sistema

## ui.settings.wows
ui-settings-wows-description = Caminho para a sua instalação do World of Warships
ui-settings-wows-directory_hint = Diretório do World of Warships
ui-settings-wows-browse = Procurar...

## ui.settings.wows.cache
ui-settings-wows-cache-heading = Cache de dados do jogo
ui-settings-wows-cache-description = Dados do jogo extraídos, para que os replays de builds antigas continuem a abrir
ui-settings-wows-cache-auto_dump = Guardar dados do jogo para compatibilidade com replays antigos
ui-settings-wows-cache-browse = Procurar
ui-settings-wows-cache-open_folder = Abrir pasta
ui-settings-wows-cache-delete_old = Eliminar versões antigas
ui-settings-wows-cache-stats = Cache de dados: { $size } em { $count ->
    [one] { $count } versão
   *[other] { $count } versões
}
ui-settings-wows-cache-check_updates = Verificar atualizações
ui-settings-wows-cache-actions = Ações da cache
ui-settings-wows-cache-actions_tooltip = Procurar atualizações ou validar builds em cache
ui-settings-wows-cache-update_all = Atualizar tudo
ui-settings-wows-cache-updates_available = { $count ->
    [one] { $count } build em cache tem dados mais recentes disponíveis
   *[other] { $count } builds em cache têm dados mais recentes disponíveis
}
ui-settings-wows-cache-validate = Validar cache
ui-settings-wows-cache-repair = Reparar
ui-settings-wows-cache-repair_needed = { $count ->
    [one] { $count } build em cache está desatualizada ou corrompida
   *[other] { $count } builds em cache estão desatualizadas ou corrompidas
}

## ui.settings.replay
ui-settings-replay-column_visibility_description = Escolha que colunas de jogador aparecem na tabela de resultados do replay. Também pode clicar com o botão direito em qualquer cabeçalho de coluna.
ui-settings-replay-show_damage_dealt_bar = Mostrar barra de dano causado
ui-settings-replay-show_damage_received_bar = Mostrar barra de dano recebido
ui-settings-replay-show_nation_flags = Mostrar bandeiras das nações
ui-settings-replay-enable_previews = Mostrar pré-visualização do minimapa ao passar o rato
ui-settings-replay-enable_previews_tooltip = Ao passar o rato sobre um replay, este é lido e reproduzido em segundo plano para criar uma pré-visualização do minimapa em ciclo. Desative esta opção em armazenamento lento.
ui-settings-replay-auto_export_data = Exportação automática de dados
ui-settings-replay-export_path_hint = Diretório de exportação automática de dados
ui-settings-replay-export_path_missing = O diretório não existe. Não é possível exportar dados para ele.
ui-settings-replay-index_all_replays = Indexar todos os replays
ui-settings-replay-current_path = Caminho do replay atual
ui-settings-replay-hide_test_ship_stats = Ocultar estatísticas de navios de teste na lista de replays
ui-settings-replay-hide_test_ship_stats_description = A lista de replays mostra NDA em vez dos valores das batalhas jogadas em navios de teste
ui-settings-replay-grouping_description = Agrupar a lista de replays por data, por navio ou não agrupar
ui-settings-replay-row_elements_description = Que detalhes cada linha da lista de replays mostra

## ui.settings.stats
ui-settings-stats-session_scope_description = Que batalhas as estatísticas de sessão contam: as que joga e adiciona manualmente, ou todas as batalhas desde a abertura da aplicação
ui-settings-stats-card_sections = Secções do cartão de estatísticas
ui-settings-stats-card_sections_description = Que secções o cartão de estatísticas mostra e a sua imagem inclui

## ui.settings.renderer
ui-settings-renderer-suppress_software_encode = Não mostrar o aviso de codificação por software
ui-settings-renderer-suppress_software_encode_description = Iniciar uma exportação de vídeo sem avisar primeiro que não foi encontrado nenhum codificador de vídeo por GPU
ui-settings-renderer-layers = Predefinições de visualização
ui-settings-renderer-layers_description = O que uma nova vista do renderizador mostra. Guardar predefinições no renderizador também grava estes valores.
ui-settings-renderer-own_ship_ranges = Alcances do próprio navio
ui-settings-renderer-own_ship_ranges_description = Os círculos de alcance com que o navio do jogador que gravou abre
ui-settings-renderer-export_timing_description = Ajustar um vídeo exportado a uma duração ou reproduzir a batalha a uma velocidade
ui-settings-renderer-codec_description = O codec de vídeo com que uma exportação é codificada. Automático escolhe o melhor que este computador pode usar.

## ui.settings.tracker
ui-settings-tracker-view_mode = Vista da partida atual
ui-settings-tracker-view_mode_description = Quanto de cada jogador a lista da partida atual mostra
ui-settings-tracker-win_rate_mode = Valores da partida atual
ui-settings-tracker-win_rate_mode_description = Se os valores da lista abrangem toda a conta de cada jogador ou apenas o navio em que está

## ui.settings.unpacker
ui-settings-unpacker-output_dir = Diretório de saída da extração
ui-settings-unpacker-output_dir_description = Onde o Desempacotador de recursos grava os ficheiros extraídos

## ui.settings.session
ui-settings-session-display_name = Nome de apresentação
ui-settings-session-suppress_ip_warning = Não mostrar aviso de endereço IP P2P
ui-settings-session-ip_warning_tooltip = As sessões colaborativas utilizam rede P2P. Outros utilizadores na sessão podem ver o seu endereço IP.
ui-settings-session-disable_auto_open = Desativar abertura automática de janelas de sessão
ui-settings-session-auto_open_tooltip = Quando ativado, as janelas de sessão (replays, quadros táticos) não abrirão automaticamente. Pode ainda abri-las a partir do menu da sessão.

## ui.settings.twitch
ui-settings-twitch-get_token = Obter token de início de sessão
ui-settings-twitch-get_token_tooltip = Utilizamos a página de início de sessão do Chatterino pois fornece um token com as permissões necessárias (basicamente um token de moderador com permissões de chat), eliminando a necessidade do programador do WoWs Toolkit alojar a sua própria página de início de sessão que teria o mesmo resultado.
ui-settings-twitch-paste_token_no_token = Colar token (nenhum token definido)
ui-settings-twitch-paste_token_tooltip = Lê a credencial da área de transferência
ui-settings-twitch-paste_token_valid = Colar token (token válido)
ui-settings-twitch-paste_token_unvalidated = A verificar token
ui-settings-twitch-paste_token_invalid = Colar token (token inválido / expirado)
ui-settings-twitch-paste_token_unavailable = Colar token (não foi possível verificar)
ui-settings-twitch-monitored_channel = Canal monitorizado (predefinição: próprio)
ui-settings-twitch-channel_not_found = O Twitch não tem nenhum canal chamado { $channel }. Em vez disso, é monitorizado o seu próprio canal.
ui-settings-twitch-not_moderator = A conta com sessão iniciada não é moderadora deste canal, pelo que não é possível ler o chat.
ui-settings-twitch-signed_in_as = Sessão iniciada como { $who }

## ui.replay
ui-replay-copy_bug_report_info = Copiar informações para o relatório de erro
ui-replay-match_age = há { $age }
ui-replay-listing_caption = Replays
ui-replay-loading_game_data_version = A carregar dados do jogo para { $version }...
ui-replay-spectator = Espetador
ui-replay-loading = A carregar...
ui-replay-preview_loading = A criar pré-visualização...
ui-replay-preview_no_game_data = Sem dados do jogo para a versão de cliente { $value }
ui-replay-preview_unreadable_because = Não foi possível ler este replay: { $value }
ui-replay-preview_unwalkable = Não foi possível percorrer a batalha deste replay: { $value }
ui-replay-preview_unknown_version = Este replay indica uma versão de cliente ilegível: { $value }
ui-replay-preview_no_map = Sem dados de mapa para { $value }
ui-replay-preview_render_failed = Não foi possível desenhar a pré-visualização: { $value }
ui-replay-preview_panicked = A pré-visualização parou devido a um erro interno: { $value }
ui-replay-incomplete_results = Resultados de partida incompletos
ui-replay-incomplete_results_tooltip = O replay ainda não possui resultados de fim de partida. Os dados serão recarregados automaticamente quando a partida terminar e os resultados forem adicionados ao replay.
ui-replay-no_chat = Nenhuma mensagem de chat foi enviada neste replay
ui-replay-chat_copy_all = Copiar tudo
ui-replay-chat_save_to_file = Guardar em ficheiro
ui-replay-chat_save_title = Guardar chat da partida
ui-replay-export_results_title = Exportar resultados
ui-replay-export_chat_save = Chat: guardar em ficheiro
ui-replay-export_chat_copy = Chat: copiar
ui-replay-results_exported = Resultados exportados
ui-replay-results-victory = Vitória
ui-replay-results-defeat = Derrota
ui-replay-results-draw = Empate
ui-replay-chat_saved = Chat guardado em { $path }
ui-replay-chat_save_failed = O chat não foi guardado: { $error }
ui-replay-team_damage = Dano à equipa:{" "}
ui-replay-team_share = { $pct } do total da equipa ({ $team })
ui-replay-economics-premium = Conta premium
ui-replay-economics-premium_none = Nenhuma
ui-replay-economics-premium_wargaming = Wargaming Premium
ui-replay-economics-premium_warships = Warships Premium
ui-replay-economics-base_credits = Créditos base
ui-replay-economics-battle_credits = Com premium
ui-replay-economics-bonuses = Bónus
ui-replay-economics-compensation = Compensação
ui-replay-economics-penalty = Penalização
ui-replay-economics-gross_credits = Créditos obtidos
ui-replay-economics-service = Manutenção
ui-replay-economics-resupply = Munições e consumíveis
ui-replay-economics-camouflage = Camuflagem
ui-replay-economics-signals = Sinais
ui-replay-economics-economic_bonuses = Bónus económicos
ui-replay-economics-doubloons = Dobrões gastos
ui-replay-economics-battle_cost = Custo da batalha
ui-replay-economics-net_credits = Créditos líquidos
ui-replay-economics-base_xp = XP base
ui-replay-economics-ship_xp = XP do navio
ui-replay-economics-free_xp = XP livre
ui-replay-economics-commander_xp = XP de comandante
ui-replay-hide_my_stats = Ocultar as minhas estatísticas de navios de teste
ui-replay-open_manually = Abrir ficheiro de replay manualmente...
ui-replay-open_directory = Abrir diretório de replays...
ui-replay-search_these_replays = Pesquisar nestes replays
ui-replay-import_constants = Importar ficheiro constants.json...
ui-replay-contributing = A contribuir { $done } de { $total ->
    [one] { $total } replay
   *[other] { $total } replays
}
ui-replay-contributed = Contribuídos { $sent } de { $total ->
    [one] { $total } replay
   *[other] { $total } replays
}
ui-replay-contribute_nothing_shared = Escolha primeiro o que partilhar nas Definições
ui-replay-contribute_none_listed = Não há replays listados para contribuir
ui-replay-contribute_not_ready = Os replays podem ser contribuídos quando os dados do jogo e as definições estiverem carregados
ui-replay-contribute_already_running = Já está a decorrer uma contribuição
ui-replay-auto_export_failed = Não foi possível exportar uma batalha: { $error }
ui-replay-auto_exported = A batalha foi exportada para { $file }
ui-replay-opened_new_battle = Aberta a nova batalha: { $battle }
ui-replay-new_battle_listed = Nova batalha: { $battle }
ui-replay-results_arrived = Chegaram os resultados da batalha { $battle }
ui-replay-constants_written = { $count ->
    [one] Foi transferido o mapeamento de resultados para { $count } build
   *[other] Foram transferidos mapeamentos de resultados para { $count } builds
}
ui-replay-constants_import_title = Importar um constants.json
ui-replay-constants_imported = O mapeamento de resultados da build { $build } foi importado
ui-replay-constants_import_failed = Esse mapeamento não foi importado: { $reason }
ui-replay-constants_no_build = Carregue primeiro uma build do jogo
ui-replay-constants_latest_written = Foi transferido o mapeamento de resultados mais recente
ui-replay-constants_check_failed = Não foi possível verificar os mapeamentos de resultados: { $reason }
ui-replay-constants_build_label = build { $build }
ui-replay-constants_generating = A atualizar as constantes do jogo para { $version }...
ui-replay-constants_generated = As constantes do jogo para { $version } foram geradas em { $seconds } s
ui-replay-constants_generation_failed = Não foi possível atualizar as constantes do jogo para { $version }: { $reason }. { $fallback }
ui-replay-constants_fallback_kept = Mantêm-se as constantes já guardadas para esta versão.
ui-replay-constants_fallback_published = A utilizar as constantes publicadas para a build { $build }.
ui-replay-constants_fallback_embedded = A utilizar as constantes incorporadas.
ui-replay-copy_latest_log = Copiar último log para a área de transferência
ui-replay-load_alt_perspective = Carregar perspetiva da outra equipa...
ui-replay-load_alt_perspective_failed = Falha ao juntar o replay: { $error }
ui-replay-not_enough_memory = Memória insuficiente para carregar os dados do jogo deste replay: são necessários { $needed } e estão disponíveis { $available }. Feche outros programas e abra o replay novamente.
ui-replay-load_alt_perspective_limit = Esta batalha já está a ser lida através de { $limit ->
    [one] { $limit } outra gravação
   *[other] { $limit } outras gravações
}
ui-replay-consumable_charges_remaining = { $remaining } restantes de { $total ->
    [one] { $total } carga
   *[other] { $total } cargas
}
ui-replay-consumable_charges_unlimited = { $used } utilizadas (cargas ilimitadas)
ui-replay-consumable_header_remaining = Restantes
ui-replay-consumable_header_total = Total
ui-replay-consumable_charges_infinite = ∞
ui-replay-consumable_sent_to = { $count ->
    [1] Enviado para { $ship } ({ $player })
   *[other] Enviado para { $ship } ({ $player }) x{ $count }
}
ui-replay-consumable_received_from = { $count ->
    [1] { $consumable } de { $ship } ({ $player })
   *[other] { $consumable } de { $ship } ({ $player }) x{ $count }
}
ui-replay-sections-supports_received = Consumíveis de suporte recebidos ({ $total }):
ui-replay-autoload_latest = Carregar automaticamente o replay mais recente
ui-replay-autoload_latest_tooltip = Abrir uma partida assim que o jogo terminar de a gravar
ui-replay-anonymize_names = Anonimizar nomes de jogadores
ui-replay-anonymize_names_tooltip = Mostrar nomes gerados em vez dos nomes dos jogadores e das tags de clã. As exportações mantêm os nomes reais.
ui-replay-hide_test_ship_stats = Ocultar estatísticas de navios de teste
ui-replay-hide_test_ship_stats_tooltip = Mostrar NDA em vez do dano, abates e classificações nas batalhas jogadas num navio de teste.
ui-replay-show_without_game_data = Mostrar replays sem dados do jogo
ui-replay-show_without_game_data_tooltip = Listar replays de versões do jogo que não estão instaladas nem na cache de dados do jogo. Só podem ser abertos depois de transferidos os dados do jogo dessa versão.
ui-replay-group_win_rate_all_modes = Contar todos os modos de jogo na taxa de vitórias dos grupos
ui-replay-group_win_rate_all_modes_tooltip = Por predefinição, os cabeçalhos de grupo contam apenas batalhas aleatórias e classificativas. Quando ativado, todos os modos de jogo contam e a taxa de vitórias não é colorida, pois as cores estão calibradas para batalhas aleatórias.
ui-replay-select_replay = Selecione um replay
ui-replay-drop_hint = Largue aqui um replay para o abrir, ou uma pasta para listar os seus replays
ui-replay-scanning = A analisar replays...
ui-replay-scanning_count = A ler o replay { $done } de { $total }
ui-replay-no_replays_in = Nenhum replay em { $folder }
ui-replay-listing_failed = Não foi possível listar os replays aqui: { $reason }
ui-replay-drop_folder_hint = Largue uma pasta na janela para a listar no seu próprio separador
ui-replay-new_tag = Novo
ui-replay-loading_game_data = A carregar dados do jogo...
ui-replay-game_data_failed = Falha ao carregar os dados do jogo: { $error }
ui-replay-group_label = Agrupamento de replays
ui-replay-column_filters = Filtros de coluna
ui-replay-row_elements = Elementos da linha
ui-replay-row_element_personal_rating = Rating pessoal
ui-replay-row_element_match_contribution = Contribuição na partida
ui-replay-row_element_division = Divisão
ui-replay-row_element_twitch = Chat da Twitch
ui-replay-row_element_damage = Dano
ui-replay-row_element_kills = Abates
ui-replay-row_element_time = Hora da batalha
ui-replay-listing_options = Opções da lista
ui-replay-open = Abrir
ui-replay-open_file = Abrir ficheiro de replay...
ui-replay-check_game_data = Verificar dados do jogo
ui-replay-check_game_data_tooltip = Verificar os dados do jogo necessários aos replays deste diretório
ui-replay-close_side_panel = Fechar painel
ui-replay-nda = NDA
ui-replay-chat = Chat
ui-replay-game_chat = Chat do jogo
ui-replay-save_to_file = Guardar em ficheiro
ui-replay-chat_copied = Chat copiado
ui-replay-copy_message = Copiar mensagem
ui-replay-actions = Ações
ui-replay-row_actions_hint = Ações do jogador (ou clique com o botão direito na linha)
ui-replay-section_match = Partida
ui-replay-section_export = Exportar
ui-replay-section_debug = Depuração
ui-replay-timeline = Linha do tempo da partida
ui-replay-row_not_indexed = não indexado
ui-replay-hover_survived = Sobreviveu
ui-replay-hover_sunk = Afundado
ui-replay-hover_not_indexed = Não indexado
ui-replay-row_kills = { $count ->
    [one] { $count } eliminação
   *[other] { $count } eliminações
}
ui-replay-row_survived = vivo
ui-replay-row_sunk = afundado
ui-replay-row_division = Divisão: { $members }
ui-replay-export_results_json = Resultados: JSON
ui-replay-export_results_cbor = Resultados: CBOR
ui-replay-export_results_csv = Resultados: CSV
ui-replay-timeline_filter_all = Todos
ui-replay-timeline_filter_none = Nenhum
ui-replay-timeline_search_hint = Pesquisar navio ou jogador
ui-replay-timeline_no_events = Nenhum evento significativo detetado.
ui-replay-timeline_no_matches = Nenhum evento corresponde ao filtro atual.
ui-replay-timeline_parsing = A analisar eventos...
ui-replay-timeline_failed = Falha ao extrair a linha do tempo da partida: { $error }
ui-replay-timeline_retry = Tentar novamente
ui-replay-timeline_export_tooltip = Aplica-se aos eventos atualmente visíveis após a filtragem.
ui-replay-timeline_copied = Linha do tempo copiada
ui-replay-timeline_event_copied = Evento copiado
ui-replay-timeline_saved = Cronologia guardada em { $path }
ui-replay-timeline_save_failed = A cronologia não foi guardada: { $error }
ui-replay-timeline_kind_health_lost = Dano elevado
ui-replay-timeline_kind_death = Destruído
ui-replay-timeline_kind_cap_contested = Ponto disputado
ui-replay-timeline_kind_cap_flipped = Ponto capturado
ui-replay-timeline_kind_cap_being_captured = Ponto em captura
ui-replay-timeline_kind_radar = Radar utilizado
ui-replay-timeline_kind_support_consumable = Consumível de apoio
ui-replay-timeline_kind_advantage = Mudança de vantagem
ui-replay-timeline_kind_disconnected = Desligado

## ui.replay.context
ui-replay-context-open_in_new_tab = Abrir em novo separador
ui-replay-context-copy_cell = Copiar célula
ui-replay-context-copy_row = Copiar linha
ui-replay-context-copy_table = Copiar tabela
ui-replay-context-copy_row_markdown = Copiar linha como Markdown
ui-replay-context-copy_table_markdown = Copiar tabela como Markdown
ui-replay-context-pin_column = Fixar coluna
ui-replay-context-unpin_column = Desafixar coluna
ui-replay-context-copied = Copiado
ui-replay-context-copy_path = Copiar caminho
ui-replay-context-copy_replays = { $count ->
    [one] Copiar replay
   *[other] Copiar { $count } replays
}
ui-replay-context-copy_paths = { $count ->
    [one] Copiar caminho
   *[other] Copiar { $count } caminhos
}
ui-replay-context-show_in_explorer = Mostrar no explorador de ficheiros
ui-replay-context-show_replay_controls = Mostrar controlos de replay
ui-replay-context-open_in_game = Abrir no jogo
ui-replay-open_in_game-game_running = Feche o jogo para ver um replay.
ui-replay-context-render_replay = Renderizar replay
ui-replay-render = { ui-replay-context-render_replay }
ui-replay-context-set_session_stats = { $count ->
    [one] Definir como estatísticas de sessão ({ $count } replay)
   *[other] Definir como estatísticas de sessão ({ $count } replays)
}
ui-replay-context-add_session_stats = { $count ->
    [one] Adicionar às estatísticas de sessão ({ $count } replay)
   *[other] Adicionar às estatísticas de sessão ({ $count } replays)
}
ui-replay-context-render_to_video = { $count ->
    [one] Exportar como vídeo
   *[other] Exportar { $count } replays como vídeo
}
ui-replay-context-render_to_clipboard = { $count ->
    [one] Exportar para a área de transferência
   *[other] Exportar { $count } replays para a área de transferência
}
ui-replay-context-generate_stats_card = { $count ->
    [one] Gerar cartão de estatísticas
   *[other] Gerar cartão de estatísticas ({ $count } replays)
}
ui-replay-context-share_on_shipbuilds = Partilhar replay no ShipBuilds

## ui.replay.share
ui-replay-share-description = O replay é carregado no ShipBuilds.com e renderizado para que qualquer pessoa com a ligação o possa ver. A anonimização substitui os nomes dos jogadores e as tags de clã, mas não o texto das mensagens do chat.
ui-replay-share-anonymize = Anonimizar nomes dos jogadores
ui-replay-share-share = Partilhar
ui-replay-share-uploading = A carregar o replay para o ShipBuilds...
ui-replay-share-link_copied = Ligação de partilha copiada: { $url }
ui-replay-share-render_failed = O ShipBuilds não conseguiu renderizar este replay. A versão do jogo pode ainda não ser suportada.
ui-replay-share-open = Abrir
ui-replay-share-too_large = O replay excede os 10 MiB que o ShipBuilds aceita.
ui-replay-share-unreadable = O ShipBuilds não conseguiu ler o replay: { $reason }
ui-replay-share-rate_limited = O ShipBuilds limita a frequência com que os replays podem ser partilhados. Tente novamente dentro de alguns minutos.
ui-replay-share-queue_full = A fila de renderização do ShipBuilds está cheia. Tente novamente dentro de { $seconds } segundos.
ui-replay-share-queue_full_later = A fila de renderização do ShipBuilds está cheia. Tente novamente em breve.
ui-replay-share-failed = Não foi possível partilhar o replay: { $error }

## ui.replay.column
ui-replay-column-visibility = Colunas visíveis
ui-replay-column-reset_visibility = Repor colunas predefinidas
ui-replay-column-none_visible = Nenhuma coluna de jogador está visível.
ui-replay-column-player_name = Nome do jogador
ui-replay-column-base_xp = XP base
ui-replay-column-ship_name = Nome do navio
ui-replay-column-hits = Acertos
ui-replay-column-heals = Curas
ui-replay-column-heals_tooltip = Número de ativações da Equipa de reparação observadas para este jogador. Pode ser impreciso para navios que não foram renderizados no ecrã (ou seja, navios inimigos que nunca foram avistados).
ui-replay-column-heals_no_repair_tooltip = Este navio não tem o consumível Equipa de reparação.
ui-replay-column-kills = Eliminações
ui-replay-column-observed_damage = Dano observado
ui-replay-column-actual_damage = Dano real
ui-replay-column-potential_damage = Dano potencial
ui-replay-column-time_lived = Tempo de vida
ui-replay-column-fires = Incêndios
ui-replay-column-floods = Alagamentos
ui-replay-column-citadels = Cidadelas
ui-replay-column-crits = Críticos
ui-replay-column-received_damage = Dano recebido
ui-replay-column-distance_traveled = Distância percorrida
ui-replay-column-skills = Perícias
ui-replay-column-personal_rating = PR
ui-replay-column-match_contribution = CB

## ui.rating
ui-rating-personal_rating = Rating pessoal
ui-rating-match_contribution = Contribuição na batalha
ui-rating-versus_average = vs. média
ui-rating-damage = Dano
ui-rating-kills = Abates
ui-rating-wins = Vitória
ui-rating-team_damage_share = Parte do dano da equipa
ui-rating-tanking = Fogo atraído
ui-rating-spotting = Avistamento
ui-rating-objectives = Objetivos
ui-rating-anti_air = Antiaéreo
ui-rating-torpedo_warnings = Alertas de torpedos
ui-rating-critical_bursts = Rajadas críticas
ui-rating-unrated_early_exit = Sem CB: a gravação terminou antes da batalha
ui-rating-mc_unrated_battle_type = Sem CB: a contribuição na batalha aplica-se apenas a batalhas Aleatórias e Classificadas

## ui.rating.detail
ui-rating-detail-versus_expected = { $actual } vs. { $expected } esperado
ui-rating-detail-wins = { $actual } vitórias vs. { $expected } esperadas
ui-rating-detail-weighted_damage = { $actual } vs. { $expected } esperado, dano a contratorpedeiros e submarinos x1.2
ui-rating-detail-team_damage_share = { $share }% do dano da equipa aos inimigos, { $even }% é uma parte igual
ui-rating-detail-tanking = { $potential } de dano potencial, { $class }x a média da classe, { $team }x uma parte igual da equipa
ui-rating-detail-spotting = { $damage } de dano de avistamento (média da classe { $baseline }), { $ships } de HP de navios avistado (média { $ships_baseline })
ui-rating-detail-objectives = Pontos: { $capture } a capturar, { $block } a bloquear, { $reset } a repor, { $battle_end } mantidos no fim, { $hold } a manter (contados a um quarto)
ui-rating-detail-anti_air_planes = { $strike ->
    [one] { $strike } avião de ataque
   *[other] { $strike } aviões de ataque
}, { $support ->
    [one] { $support } caça ou avião de reconhecimento
   *[other] { $support } caças e aviões de reconhecimento
}
ui-rating-detail-anti_air_damage = { $damage } de dano AA
ui-rating-detail-torpedo_warnings = { $threatening ->
    [one] { $threatening } torpedo ameaçador avistado
   *[other] { $threatening } torpedos ameaçadores avistados
}
ui-rating-detail-critical_bursts = { $count ->
    [one] { $count } rajada crítica
   *[other] { $count } rajadas críticas
}: { $bursts }. Visível apenas para navios perto do jogador que gravou
ui-rating-detail-critical_burst = { $share }% de { $ship } em { $seconds } s
ui-rating-detail-critical_burst_at_once = { $share }% de { $ship } de uma só vez

## ui.personal_rating
ui-personal_rating-unrated_hover = O rating pessoal aplica-se apenas a batalhas aleatórias e ranqueadas.

## ui.rating.basis
ui-rating-basis-static = Estático
ui-rating-basis-dynamic = Dinâmico
ui-rating-basis-static_explained = Estático: medido face a uma constante fixa ou a uma referência da classe
ui-rating-basis-dynamic_explained = Dinâmico: medido face aos valores esperados do wows-numbers ou aos outros jogadores desta batalha

## ui.replay.group
ui-replay-group-date = Data
ui-replay-group-ship = Navio
ui-replay-group-none = Nenhum

## ui.replay.player
ui-replay-player-hidden_profile = O jogador tem um perfil oculto
ui-replay-player-never_connected = O jogador nunca se ligou à partida
ui-replay-player-disconnected_at = Desligou-se
ui-replay-player-reconnected_at = Voltou a ligar-se
ui-replay-player-disconnect_duration = Duração
ui-replay-player-reconnect_unknown = Não registado

## ui.replay.build
ui-replay-build-open_shiptool = Abrir build no ShipTool
ui-replay-build-open_in_ship_builder = Abrir build no WoWs SB
ui-replay-build-copy_link = Copiar ligação da build
ui-replay-build-copy_short_link = Copiar ligação curta da build
ui-replay-build-link_copied = Ligação da build copiada
ui-replay-build-open_wows_numbers = Abrir página do WoWs Numbers
ui-replay-build-not_spotted = Este navio nunca foi avistado. Informações da build indisponíveis.

## ui.replay.sections
ui-replay-sections-achievements = Conquistas
ui-replay-sections-ribbons = Fitas
ui-replay-sections-modules = Módulos:
ui-replay-sections-modules_none = Sem módulos
ui-replay-sections-signals = Sinalizadores:
ui-replay-sections-loadout = Configuração:
ui-replay-sections-loadout_none = Sem configuração
ui-replay-sections-captain_skills = Perícias do capitão:
ui-replay-sections-captain_skills_none = Sem perícias do capitão
ui-replay-sections-consumables = Consumíveis:
ui-replay-sections-fire_chance = Probabilidade efetiva de incêndio
ui-replay-sections-fire_chance_expected = esperados
ui-replay-sections-fire_chance_fires = { $fires ->
    [one] { $fires } incêndio
   *[other] { $fires } incêndios
}
ui-replay-sections-fire_chance_eligible_hits = { $hits ->
    [one] { $hits } acerto que poderia ter iniciado um
   *[other] { $hits } acertos que poderiam ter iniciado um
}
ui-replay-sections-fire_chance_ships = em { $ships ->
    [one] { $ships } navio alvo
   *[other] { $ships } navios alvo
}
ui-replay-sections-fire_chance_expected_fires = esperados { $fires } incêndios
ui-replay-sections-fire_chance_per_ship = Por navio alvo
ui-replay-sections-fire_chance_no_eligible_hits = nenhum acerto poderia ter iniciado um incêndio
ui-replay-sections-fire_chance_formula = Fórmula de probabilidade de incêndio do atacante
ui-replay-sections-fire_chance_formula_base = burnProb base
ui-replay-sections-fire_chance_formula_clamped = limitado
ui-replay-sections-fire_chance_breakdown = Detalhamento
ui-replay-sections-fire_chance_shells_fired = { $count ->
    [one] projétil HE disparado
   *[other] projéteis HE disparados
}
ui-replay-sections-fire_chance_he_hits = { $count ->
    [one] acerto HE num navio
   *[other] acertos HE num navio
}
ui-replay-sections-fire_chance_no_target_ship = { $count ->
    [one] acerto HE não atribuível a um navio alvo
   *[other] acertos HE não atribuíveis a um navio alvo
}
ui-replay-sections-fire_chance_eligible = poderiam ter iniciado um incêndio
ui-replay-sections-fire_chance_ribbons = { $count ->
    [one] fita SetFire
   *[other] fitas SetFire
}
ui-replay-sections-fire_chance_ribbons_credited = atribuídas a um projétil
ui-replay-sections-fire_chance_ribbons_uncredited = não atribuídas
ui-replay-sections-fire_chance_unattributed_no_burn_state = nenhuma alteração do estado de incêndio com que a associar
ui-replay-sections-fire_chance_unattributed_already_credited = um incêndio anterior já utilizou o acerto próximo
ui-replay-sections-fire_chance_unattributed_secondary_contest = uma das nossas secundárias poderia igualmente tê-lo iniciado
ui-replay-sections-fire_chance_unattributed_hit_contest = todos os nossos acertos próximos eram ambíguos com outro
ui-replay-sections-fire_chance_unattributed_all_excluded = todos os nossos acertos próximos já tinham sido excluídos
ui-replay-sections-fire_chance_unattributed_none_could_burn = nenhum acerto nosso próximo poderia ter iniciado um incêndio
ui-replay-sections-fire_chance_unattributed_no_hit = nenhum acerto nosso ocorreu dentro da janela
ui-replay-sections-fire_chance_not_applicable = vítima já destruída, não aplicável
ui-replay-sections-fire_chance_copied = Detalhamento da probabilidade de incêndio copiado
ui-replay-sections-fire_chance_click_to_copy = Clique para copiar este detalhamento
ui-replay-sections-fire_chance_exclusion_already_burning = secção já em chamas
ui-replay-sections-fire_chance_exclusion_victim_build_unknown = build da vítima desconhecida, as zonas de incêndio podem estar fundidas
ui-replay-sections-fire_chance_exclusion_damage_control_active = Equipa de controlo de avarias ativa
ui-replay-sections-fire_chance_exclusion_damage_control_unknown = estado do controlo de avarias desconhecido
ui-replay-sections-fire_chance_exclusion_observation_gap = lacuna de observação
ui-replay-sections-fire_chance_exclusion_consumable_unreliable = modelo de ativação de consumíveis pouco fiável
ui-replay-sections-fire_chance_exclusion_victim_fate_unknown = destino da vítima desconhecido
ui-replay-sections-fire_chance_exclusion_hit_type_does_not_roll = este tipo de acerto não sorteia incêndio
ui-replay-sections-fire_chance_exclusion_no_geometry = sem geometria da secção de incêndio
ui-replay-sections-fire_chance_exclusion_impact_unplaceable = não foi possível situar o impacto no navio a que o associámos
ui-replay-sections-fire_chance_exclusion_victim_pose_unknown = posição da vítima desconhecida no momento do impacto
ui-replay-sections-fire_chance_exclusion_ambiguous_hit = ambíguo com outro acerto nosso
ui-replay-sections-damage_events = Eventos de dano

## ui.replay.debug
ui-replay-debug-view_raw_metadata = Ver metadados brutos do jogador
ui-replay-debug-raw_metadata = Metadados brutos
ui-replay-debug-raw_results = Resultados em bruto
ui-replay-debug-mapped_results = Resultados mapeados
ui-replay-debug-player_metadata = Metadados do jogador
ui-replay-debug-search = Pesquisar
ui-replay-debug-previous_match = Resultado anterior (Shift+Enter)
ui-replay-debug-next_match = Resultado seguinte (Enter)

## ui.replay.controls
ui-replay-controls-window_title = Controlos de replay
ui-replay-controls-unavailable = Controlos não disponíveis (commands.scheme.xml não encontrado nos ficheiros do jogo).

## ui.collab
ui-collab-session = Sessão
ui-collab-starting = A iniciar sessão...
ui-collab-session_active = Sessão ativa
ui-collab-connected_to_session = Ligado à sessão
ui-collab-session_token = Token da sessão:
ui-collab-toggle_visibility = Alternar visibilidade do token
ui-collab-copy_token = Copiar token
ui-collab-token_copied = Token copiado para a área de transferência
ui-collab-copy_web_link = Copiar ligação web
ui-collab-web_link_copied = Ligação web copiada para a área de transferência
ui-collab-copy_localhost_link = Copiar ligação localhost
ui-collab-localhost_copied = Ligação localhost copiada para a área de transferência
ui-collab-connected_count = { $count } ligados
ui-collab-promote_cohost = Promover a coanfitrião
ui-collab-permissions = Permissões
ui-collab-lock_annotations = Bloquear anotações
ui-collab-lock_settings = Bloquear definições
ui-collab-reset_overrides = Repor substituições do cliente
ui-collab-reset_overrides_tooltip = Repor todas as alterações de definições de apresentação do cliente
ui-collab-leave = Sair
ui-collab-role_host = Anfitrião
ui-collab-role_cohost = Coanfitrião
ui-collab-you = (tu)
ui-collab-display_name = Nome de apresentação:
ui-collab-display_name_hint = O teu nome...
ui-collab-enter_display_name = Introduz um nome de apresentação primeiro
ui-collab-host_session = Alojar uma sessão
ui-collab-start_session = Iniciar sessão
ui-collab-join_session = Entrar numa sessão
ui-collab-paste_and_join = Colar token e entrar
ui-collab-clipboard_empty = A área de transferência está vazia
ui-collab-invalid_token = Token inválido: { $error }
ui-collab-no_runtime = Não foi possível iniciar a sessão: sem runtime
ui-collab-shared_windows = Janelas partilhadas
ui-collab-max_boards = Máximo de { $count } quadros táticos abertos
ui-collab-watching = A assistir
ui-collab-waiting_for_frames = A aguardar a chegada da batalha
ui-collab-open = Abrir
ui-collab-open_for_everyone = Abrir para todos
ui-collab-tactics_board = Quadro tático

## battle
battle-victory = VITÓRIA
battle-defeat = DERROTA
battle-draw = EMPATE
battle-battle_starts_in = A BATALHA COMEÇA EM

## finish_type
finish_type-unknown = Batalha terminada
finish_type-extermination = Todos os navios inimigos destruídos
finish_type-base_captured = Base capturada
finish_type-timeout = Tempo esgotado
finish_type-failure = Missão falhada
finish_type-technical = Finalização técnica
finish_type-score = Limite de pontuação atingido
finish_type-score_on_timeout = Vantagem de pontuação no limite de tempo
finish_type-pve_success = Missão cumprida
finish_type-pve_failed = Missão falhada
finish_type-score_zero = Pontuação esgotada
finish_type-score_excess = Limite de pontuação excedido

## death_cause
death_cause-unknown = Desconhecida ({ $name })
death_cause-artillery = Bateria principal
death_cause-secondaries = Bateria secundária
death_cause-torpedo = Torpedos
death_cause-dive_bomber = Bombas
death_cause-aerial_torpedo = Torpedos aéreos
death_cause-fire = Incêndio
death_cause-ramming = Abalroamento
death_cause-terrain = Terreno
death_cause-flooding = Alagamento
death_cause-mirror = Dano à equipa refletido
death_cause-sea_mine = Mina marítima
death_cause-special = Especial
death_cause-depth_charge = Cargas de profundidade
death_cause-aerial_rocket = Foguetes
death_cause-detonation = Detonação
death_cause-health = Pontos de vida esgotados
death_cause-ap_shell = Projétil AP
death_cause-he_shell = Projétil HE
death_cause-cs_shell = Projétil SAP
death_cause-fel = Fel
death_cause-portal = Portal
death_cause-skip_bombs = Bombas de ressalto
death_cause-sector_wave = Onda de setor
death_cause-acid = Ácido
death_cause-laser = Laser
death_cause-match = Partida
death_cause-timer = Temporizador
death_cause-aerial_depth_charge = Cargas de profundidade aéreas
death_cause-event_1 = Arma de evento 1
death_cause-event_2 = Arma de evento 2
death_cause-event_3 = Arma de evento 3
death_cause-event_4 = Arma de evento 4
death_cause-event_5 = Arma de evento 5
death_cause-event_6 = Arma de evento 6
death_cause-missile = Míssil

## ui.replay.kills
ui-replay-kills-destroyed = Navios destruídos
ui-replay-kills-destroyed_by = Destruído por
ui-replay-kills-destroyed_no_killer = Destruído

## ui.stats
ui-stats-overview = Visão geral
ui-stats-sample_notice = Dados de exemplo, não jogos gravados
ui-stats-div_all = Todas
ui-stats-div_solo = Solo
ui-stats-div_div = Div
ui-stats-filters = Filtros
ui-stats-own_filters = Filtrar este gráfico de forma independente
ui-stats-own_filters_tooltip = Restringir este gráfico sem alterar o que os outros painéis mostram
ui-stats-mode_label = Modo:
ui-stats-clear = Limpar
ui-stats-pr = PR:
ui-stats-mc = CB:
ui-stats-best_frags = Melhor: { $ship } ({ $count ->
    [one] { $count } eliminação
   *[other] { $count } eliminações
})
ui-stats-max_damage = Dano máx: { $ship } ({ $damage })
ui-stats-total_free_xp = XP livre: { $xp }
ui-stats-total_gross_credits = Créditos obtidos: { $credits }
ui-stats-total_net_credits = Créditos líquidos: { $credits }
ui-stats-copy_markdown = Copiar como Markdown
ui-stats-copy_image = Copiar como imagem
ui-stats-copy_image_done = Gráfico copiado para a área de transferência
ui-stats-copy_image_failed = Não foi possível copiar o gráfico
ui-stats-copy_csv = Copiar como CSV
ui-stats-remove_games_hint = Remover todas as partidas de { $ship } (Ctrl+Click para saltar confirmação)
ui-stats-settings = Definições
ui-stats-options = Opções
ui-stats-ships = Navios
ui-stats-filter_ships = Filtrar navios do gráfico
ui-stats-all_ships = Todos
ui-stats-no_ships = Nenhum
ui-stats-search_ships = Pesquisar navios...
ui-stats-no_ship_matches = Nenhum navio corresponde a esta pesquisa
ui-stats-search_statistics = Pesquisar estatísticas
ui-stats-no_statistic_matches = Nenhuma estatística corresponde a esta pesquisa
ui-stats-ship_selection_count = { $selected } de { $total } selecionados
ui-stats-all_ships_tooltip = Selecionar todos os navios correspondentes
ui-stats-no_ships_tooltip = Limpar a seleção de navios correspondentes
ui-stats-limit_to_recent = Limitar a partidas recentes
ui-stats-limit_to_recent_tooltip = O limite aplica-se por navio em Navios e Gráficos, e a todas as partidas em Visão geral.
ui-stats-division_label = Divisão:
ui-stats-add_chart = Adicionar gráfico
ui-stats-clear_tooltip = Esquecer todas as partidas registadas
ui-stats-clear_failed = Não limpo: { $reason }
ui-stats-clear_ship_confirm = Prima novamente para esquecer as partidas deste navio
ui-stats-copy_table = Copiar esta tabela
ui-stats-copied = Copiado para a área de transferência
ui-stats-no_games = Nenhuma partida registada para os filtros atuais
ui-stats-nothing_to_plot = Nada a representar para os filtros atuais
ui-stats-column_ship = Navio
ui-stats-column_battles = Batalhas
ui-stats-column_win_rate = Taxa de vitórias
ui-stats-column_avg_damage = Dano médio
ui-stats-column_avg_frags = Abates médios
ui-stats-frags = { $count ->
    [one] { $count } abate
   *[other] { $count } abates
}
ui-stats-statistic = Estatística
ui-stats-open_directory_stats = Estatísticas do diretório
ui-stats-open_directory_stats_tooltip = Abrir estatísticas de todos os replays deste diretório e dos seus subdiretórios
ui-stats-directory_stats_unavailable = Os dados do jogo ainda estão a carregar
ui-stats-directory_reading_task = A ler replays para as estatísticas do diretório...
ui-stats-directory_walking = A procurar replays...
ui-stats-directory_scanning = A verificar { $done } de { $total ->
    [one] { $total } replay...
   *[other] { $total } replays...
}
ui-stats-directory_reading = A ler { $done } de { $total ->
    [one] { $total } replay...
   *[other] { $total } replays...
}
ui-stats-directory_reload = Recarregar
ui-stats-directory_reload_tooltip = Ler novamente os replays deste diretório
ui-stats-open_search_stats_tooltip = Abrir estatísticas de todos os replays que correspondem a esta consulta
ui-stats-search_reading_task = A ler replays para as estatísticas da pesquisa...
ui-stats-search_reload_tooltip = Executar novamente a consulta e ler os replays correspondentes
ui-stats-search_all_replays = Todos os replays
ui-stats-directory_skipped = { $count ->
    [one] { $count } replay ignorado
   *[other] { $count } replays ignorados
}
ui-stats-directory_skipped_detail =
    Ilegíveis: { $unreadable }
    Sem dados do jogo para a sua build: { $missing_build }
    Sem resultados da batalha: { $no_results }
ui-stats-chart = Gráfico
ui-stats-combine_ships = Combinar navios
ui-stats-running_average = Média acumulada
ui-stats-value_labels = Rótulos de valores
ui-stats-reset_view = Repor vista
ui-stats-keep_current_layout = Manter disposição atual
ui-stats-session_title = Estatísticas de sessão
ui-stats-session_manual = Manual
ui-stats-session_since_opened = Desde a abertura da aplicação
ui-stats-session_manual_tooltip = A sessão contém as batalhas que joga e os replays que define ou adiciona a partir da lista de replays. É mantida entre execuções.
ui-stats-session_since_opened_tooltip = A sessão contém todas as batalhas iniciadas às { $time } ou depois, quando a aplicação foi aberta. A sua sessão manual é mantida e regressa quando muda para Manual.
ui-stats-session_battles = { $count ->
    [one] { $count } batalha
   *[other] { $count } batalhas
}
ui-stats-session_chip_manual = Sessão: { $battles }
ui-stats-session_chip_since = Sessão desde { $time }: { $battles }
ui-stats-session_empty_title = Ainda não há batalhas nesta sessão
ui-stats-session_empty_manual = As batalhas que joga entram na sessão quando terminam. Também pode definir ou adicionar replays a partir do menu da lista de replays.
ui-stats-session_empty_since = As batalhas que comecem depois das { $time } entram na sessão quando terminam.
ui-stats-session_set_add_unavailable = A sessão contém batalhas desde as { $time }. Mude para Manual para definir ou adicionar replays.
ui-stats-clear_unavailable_since = Uma sessão desde a abertura da aplicação não é guardada. Mude para Manual para limpar a sessão guardada.
ui-stats-charts_save_failed = Definições dos gráficos não guardadas: { $reason }
ui-stats-layout_save_failed = Disposição dos gráficos não guardada: { $reason }
ui-stats-axis_game = Partida
ui-stats-chart_hover_game = Partida { $number }, { $time }
ui-stats-series_average = { $stat } (média)
ui-stats-series_running = { $stat } (acumulada)
ui-stats-series_more = +{ $count } mais
ui-stats-mode_random = Aleatórias
ui-stats-mode_ranked = Classificativas
ui-stats-mode_other = Outras
ui-stats-win_rate_rated_only = A taxa de vitórias conta apenas batalhas aleatórias e classificativas
ui-stats-win_rate_breakdown_line = { $mode }: { $rate } (batalhas: { $battles })
ui-stats-matches = Partidas
ui-stats-column_time = Hora
ui-stats-column_mode = Modo
ui-stats-column_result = Resultado
ui-stats-keep_game = Contar esta partida nas estatísticas
ui-stats-leave_out_game = Excluir esta partida das estatísticas
ui-stats-leave_out_ship = Excluir todas as partidas com { $ship }
ui-stats-leave_out_ship_hint = Excluir { $ship } das estatísticas
ui-stats-keep_all_games = Contar todas as partidas
ui-stats-keep_all_games_tooltip = Voltar a contar todas as partidas excluídas manualmente
ui-stats-left_out_only = Apenas excluídas
ui-stats-match_count = { $shown } de { $total ->
    [one] { $total } partida
   *[other] { $total } partidas
}, { $left_out } excluídas
ui-stats-no_matches = Nenhuma partida corresponde aos filtros atuais
ui-stats-search_matches = Pesquisar por navio...
ui-stats-ship_filter_tooltip = Escolha quais navios contam nas estatísticas
ui-stats-keep_ships_tooltip = Contar todos os navios correspondentes
ui-stats-leave_out_ships_tooltip = Excluir todos os navios correspondentes das estatísticas
ui-stats-dates = Datas
ui-stats-all_dates = Todas as datas
ui-stats-clear_dates = Mostrar todas as datas
ui-stats-games_left_out = { $count ->
    [one] { $count } partida excluída
   *[other] { $count } partidas excluídas
}
ui-stats-reset_filters = Redefinir filtros
ui-stats-reset_filters_tooltip = Mostrar todas as partidas: sem limite, período, divisão, modo ou navios e partidas excluídos

## ui.stats.card
ui-stats-card-no_selection = Selecione primeiro os replays para o cartão na lista de replays.
ui-stats-card-no_game_data = Os replays só podem ser lidos depois de os dados do jogo serem carregados.
ui-stats-card-reading = A ler batalhas para o cartão de estatísticas: { $done } de { $total }
ui-stats-card-read_failed = Não foi possível ler as batalhas para o cartão de estatísticas: { $reason }
ui-stats-card-dialog_title = Cartão de estatísticas
ui-stats-card-title_label = Título
ui-stats-card-copy = Copiar como imagem
ui-stats-card-copy_section = Copiar esta secção como imagem
ui-stats-card-copied = Cartão de estatísticas copiado para a área de transferência
ui-stats-card-copy_failed = Não foi possível copiar o cartão de estatísticas: { $reason }
ui-stats-card-save = Guardar como PNG
ui-stats-card-save_title = Guardar cartão de estatísticas
ui-stats-card-saved = Cartão de estatísticas guardado em { $path }
ui-stats-card-save_failed = Não foi possível guardar o cartão de estatísticas: { $reason }
ui-stats-card-close = Fechar
ui-stats-card-nothing_shown = Ative uma secção para a mostrar aqui.
ui-stats-card-battles = Batalhas
ui-stats-card-default_title = { $kind } { $dates }
ui-stats-card-date_range = { $first } - { $last }
ui-stats-card-battle_count = { $count ->
    [one] { $count } batalha
   *[other] { $count } batalhas
}
ui-stats-card-section-overview = Visão geral
ui-stats-card-section-endings = Como terminaram as batalhas
ui-stats-card-section-lengths = Duração das batalhas
ui-stats-card-section-players = Jogadores
ui-stats-card-section-trades = Trocas de HP
ui-stats-card-section-ships = Por navio
ui-stats-card-section-tiers = Por nível
ui-stats-card-section-classes = Por classe
ui-stats-card-section-nations = Por nação
ui-stats-card-section-maps = Por mapa
ui-stats-card-section-opponents = Clãs adversários
ui-stats-card-section-battles = Batalhas
ui-stats-card-total_battles = Batalhas
ui-stats-card-wins_label = Vitórias
ui-stats-card-losses_label = Derrotas
ui-stats-card-draws_label = Empates
ui-stats-card-count_share = { $count } ({ $share })
ui-stats-card-avg_damage = Dano méd.
ui-stats-card-avg_frags = Abates méd.
ui-stats-card-avg_base_xp = XP base méd.
ui-stats-card-avg_spotting = Dano de avistamento méd.
ui-stats-card-avg_potential = Dano potencial méd.
ui-stats-card-survival_rate = Sobrevivência
ui-stats-card-stomps = Vitórias esmagadoras
ui-stats-card-stomps_hint = Vitórias terminadas até { $minutes } minutos após o início da batalha.
ui-stats-card-stomped = Derrotas esmagadoras
ui-stats-card-stomped_hint = Derrotas terminadas até { $minutes } minutos após o início da batalha.
ui-stats-card-close_wins = Vitórias renhidas
ui-stats-card-close_losses = Derrotas renhidas
ui-stats-card-close_hint = Decididas pelo limite de pontos ou pelo tempo com as equipas separadas por { $points } pontos ou menos, ou decididas de outra forma com { $seconds } segundos ou menos no relógio.
ui-stats-card-ending-elimination = Equipa eliminada
ui-stats-card-ending-points_limit = Limite de pontos atingido
ui-stats-card-ending-timeout = Vantagem de pontos no fim do tempo
ui-stats-card-ending-points_depleted = Pontos esgotados
ui-stats-card-ending-base_captured = Base capturada
ui-stats-card-ending-other = Outro
ui-stats-card-ending-unknown = Desconhecido
ui-stats-card-length_min = Mais curta
ui-stats-card-length_median = Mediana
ui-stats-card-length_mode = Mais comum
ui-stats-card-length_mode_value = { $minute }-{ $next } min
ui-stats-card-length_mode_hint = { $count ->
    [one] { $count } batalha terminou neste minuto.
   *[other] { $count } batalhas terminaram neste minuto.
}
ui-stats-card-length_max = Mais longa
ui-stats-card-tier = Nível { $tier }
ui-stats-card-hp_ratio = { $ratio }x
ui-stats-card-column-ending = Final
ui-stats-card-column-wins = Vitórias
ui-stats-card-column-share_of_wins = Das vitórias
ui-stats-card-column-losses = Derrotas
ui-stats-card-column-share_of_losses = Das derrotas
ui-stats-card-column-player = Jogador
ui-stats-card-column-battles = Batalhas
ui-stats-card-column-recorded = Gravadas
ui-stats-card-column-avg_damage = Dano méd.
ui-stats-card-column-avg_spotting = Avistamento méd.
ui-stats-card-column-avg_potential = Potencial méd.
ui-stats-card-column-hp_dealt = Causado / HP próprio
ui-stats-card-column-hp_received = Recebido / HP próprio
ui-stats-card-column-enemies_damaged = Inimigos atingidos
ui-stats-card-column-target_classes = Dano por classe de alvo
ui-stats-card-column-clan = Clã
ui-stats-card-column-result = Resultado
ui-stats-card-column-map = Mapa
ui-stats-card-column-ship = Navio
ui-stats-card-column-tier = Nível
ui-stats-card-column-class = Classe
ui-stats-card-column-nation = Nação
ui-stats-card-column-length = Duração
ui-stats-card-column-damage = Dano
ui-stats-card-column-win_rate = Taxa de vitória
ui-stats-card-result_win = V
ui-stats-card-result_loss = D
ui-stats-card-result_draw = E
ui-stats-card-result_unknown = ?
ui-stats-card-class_short-carrier = CV
ui-stats-card-class_short-battleship = BB
ui-stats-card-class_short-cruiser = CA
ui-stats-card-class_short-destroyer = DD
ui-stats-card-class_short-submarine = SS
ui-stats-card-more_rows = +{ $count } mais
ui-stats-card-note_unreported = { $count ->
    [one] { $count } batalha é de uma versão sem resultados de batalha; o seu dano, abates, avistamento e XP não são contados.
   *[other] { $count } batalhas são de uma versão sem resultados de batalha; o seu dano, abates, avistamento e XP não são contados.
}
ui-stats-card-note_undecided = { $count ->
    [one] { $count } batalha não tem resultado registado.
   *[other] { $count } batalhas não têm resultado registado.
}
ui-stats-card-note_no_results = { $count ->
    [one] { $count } replay não tem resultados de batalha (saída antecipada ou não terminado) e não é contado.
   *[other] { $count } replays não têm resultados de batalha (saída antecipada ou não terminados) e não são contados.
}
ui-stats-card-note_missing_build = { $count ->
    [one] { $count } replay é de uma versão do jogo sem dados do jogo aqui e não é contado.
   *[other] { $count } replays são de versões do jogo sem dados do jogo aqui e não são contados.
}
ui-stats-card-note_unreadable = { $count ->
    [one] { $count } replay não pôde ser lido e não é contado.
   *[other] { $count } replays não puderam ser lidos e não são contados.
}
ui-stats-card-note_merged = { $count ->
    [one] Foi juntada { $count } gravação adicional de uma batalha listada.
   *[other] Foram juntadas { $count } gravações adicionais de batalhas listadas.
}
ui-stats-card-note_unmeasured = { $count ->
    [one] { $count } batalha não tem duração registada.
   *[other] { $count } batalhas não têm duração registada.
}
ui-stats-card-note_players = Cada jogador que gravou uma batalha e os seus colegas de clã na mesma equipa. Gravadas conta as batalhas que um jogador gravou.
ui-stats-card-note_not_reported = Um traço indica um valor que os resultados da batalha não reportaram.
ui-stats-card-note_trades = Dano causado e recebido como múltiplos do HP inicial do próprio jogador, segundo os resultados da batalha.
ui-stats-card-note_no_targets = O dano por alvo estava em falta nos resultados de { $count } de { $total } batalhas de jogadores.
ui-stats-card-note_unnamed_opponents = { $count ->
    [one] { $count } batalha não teve um único clã adversário.
   *[other] { $count } batalhas não tiveram um único clã adversário.
}

## ui.stats.table
ui-stats-table-min = Mín
ui-stats-table-max = Máx
ui-stats-table-total = Total
ui-stats-table-average = Média
ui-stats-chart_line = Linha
ui-stats-chart_bar = Barras

## ui.player_tracker
ui-player_tracker-populate_from_replays = Preencher dados a partir de replays
ui-player_tracker-find_matches = Procurar partidas
ui-player_tracker-open_wows_numbers = Abrir no wows-numbers
ui-player_tracker-open_shipbuilds = Abrir builds no shipbuilds
ui-player_tracker-subtab_players = Jogadores
ui-player_tracker-filter_hint = Filtrar por jogador ou clã...
ui-player_tracker-time_period = Período
ui-player_tracker-allies = Aliados
ui-player_tracker-enemies = Inimigos
ui-player_tracker-live_no_directory = Defina o diretório do World of Warships para acompanhar batalhas
ui-player_tracker-live_checking = A verificar se há uma batalha em curso...
ui-player_tracker-live_none = Nenhuma batalha em curso
ui-player_tracker-live_loading_build = A carregar os dados de navios desta build; os nomes e as classes aparecem quando terminar.
ui-player_tracker-live_build_load_failed = Falha ao carregar os dados do jogo desta batalha: { $reason }
ui-player_tracker-session_matches = Partidas da sessão
ui-player_tracker-session_match_none = Escolha uma partida da sessão
ui-player_tracker-session_match_ship = { $time } - { $ship }
ui-player_tracker-session_match_latest = Última partida - { $match_label }
ui-player_tracker-session_matches_hint = As partidas são mantidas até fechar a aplicação.
ui-player_tracker-waiting_for_index = A aguardar o índice de replays
ui-player_tracker-loading_clans = A carregar clãs...
ui-player_tracker-loading_players = A carregar jogadores...
ui-player_tracker-index_failed = Não foi possível ler o índice: { $reason }
ui-player_tracker-no_players = Nenhum jogador indexado neste período
ui-player_tracker-note_not_saved = Não guardado: { $reason }
ui-player_tracker-subtab_current_match = Partida atual
ui-player_tracker-encounters_hover = Visto { $total ->
    [one] { $total } vez
   *[other] { $total } vezes
} no total, { $range } no período selecionado. Visto pela última vez { $last }.
ui-player_tracker-never_encountered = Nunca visto antes
ui-player_tracker-copy_wg_id = Clique para copiar o WG ID
ui-player_tracker-copied_wg_id = WG ID { $id } copiado
ui-player_tracker-aliases_hover = Também conhecido como: { $names }
ui-player_tracker-notes_hint = Notas sobre este jogador
ui-player_tracker-nickname_hint = Alcunha mostrada em vez do nome no jogo
ui-player_tracker-real_name_hover = Nome no jogo: { $name }
ui-player_tracker-annotation_title = Alcunha e nota para { $name }
ui-player_tracker-set_nickname = Definir alcunha...
ui-player_tracker-change_nickname = Alterar alcunha...
ui-player_tracker-clear_nickname = Limpar alcunha
ui-player_tracker-add_note = Adicionar nota...
ui-player_tracker-edit_note = Editar nota...
ui-player_tracker-save_annotation = Guardar
ui-player_tracker-arena_count = { $count ->
    [one] { $count } partida registada
   *[other] { $count } partidas registadas
}
ui-player_tracker-last_encountered_exact = Último encontro { $timestamp }
ui-player_tracker-subtab_clans = Clãs
ui-player_tracker-clan_no_data = Ainda não há encontros com clãs registados.
ui-player_tracker-find_clan_matches = Procurar partidas que mencionem esta tag. O índice não tem um campo exclusivo de clã, por isso os nomes de jogadores que contenham a tag também correspondem.
ui-player_tracker-clan_sightings_hover = { $range } destes ocorrem no período selecionado.
ui-player_tracker-clan_member_matches = visto em { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
}
ui-player_tracker-show_division_mates = Mostrar colegas de divisão
ui-player_tracker-show_division_mates_hover = Contar as partidas que jogou em divisão. Desativado por predefinição, já que encontrou esses jogadores porque foi você que os convidou. As outras partidas contra os mesmos jogadores são sempre contadas.
ui-player_tracker-seen_in_twitch_chat = Visto no chat da Twitch
ui-player_tracker-seen_in_twitch_chat_hover = Mostrar apenas os jogadores cujo nome correspondeu a um utilizador do chat da Twitch durante uma partida consigo.
ui-player_tracker-twitch_seen_hover = Visto no chat da Twitch como { $logins } em { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
} consigo
ui-player_tracker-win_rate_overall = Geral
ui-player_tracker-win_rate_ship = Navio
ui-player_tracker-view_compact = Compacta
ui-player_tracker-view_detailed = Detalhada
ui-player_tracker-ship_stats = Estatísticas do navio
ui-player_tracker-stats_mode_random = Estatísticas de batalhas aleatórias
ui-player_tracker-stats_mode_random_hover = As taxas de vitória, batalhas, dano e valores dos navios vêm das batalhas aleatórias dos jogadores, não de batalhas deste tipo.
ui-player_tracker-stats_resolving = A ler a lista de jogadores da partida...
ui-player_tracker-roster_unavailable = Não foi possível ler a lista de jogadores a partir do replay
ui-player_tracker-stats_fetching = A obter estatísticas dos jogadores...
ui-player_tracker-stats_unavailable = Estatísticas indisponíveis: { $reason }
ui-player_tracker-stats_rate_limited = Limite de pedidos atingido, nova tentativa em { $minutes } min
ui-player_tracker-stats_hidden = O perfil deste jogador é privado
ui-player_tracker-stats_no_data = Sem estatísticas para este jogador
ui-player_tracker-stats_unplayed_ship = Sem batalhas registadas neste navio
ui-player_tracker-pr_overall_hover = PR da conta em todos os navios
ui-player_tracker-pr_ship_hover = PR neste navio
ui-player_tracker-win_rate_hover_line = { $label }: { $rate } em { $count ->
    [one] { $battles } batalha
   *[other] { $battles } batalhas
}
ui-player_tracker-win_rate_hover_line_damage = { $label }: { $rate } em { $count ->
    [one] { $battles } batalha
   *[other] { $battles } batalhas
}, { $damage } de dano médio
ui-player_tracker-team_average_win_rate = WR méd.: { $rate }
ui-player_tracker-team_players = { $count ->
    [one] { $count } jogador
   *[other] { $count } jogadores
}
ui-player_tracker-debug_replay_picker = Depuração: tratar um replay como a partida atual
ui-player_tracker-debug_replay_picker_hover = Carrega neste separador a lista de jogadores de um replay terminado, para que o percurso das estatísticas possa ser exercitado fora de uma batalha.
ui-player_tracker-debug_replay_none = Escolha um replay

## ui.player_tracker.column
ui-player_tracker-column-win_rate = WR
ui-player_tracker-column-personal_rating = PR
ui-player_tracker-column-battles = Batalhas
ui-player_tracker-column-avg_damage = Dano
ui-player_tracker-column-encounters = Vistos
ui-player_tracker-column-clan = Clã
ui-player_tracker-column-player_name = Nome do jogador
ui-player_tracker-column-total_encounters = Total de encontros
ui-player_tracker-column-encounters_in_range = Encontros no período
ui-player_tracker-column-last_encountered = Último encontro
ui-player_tracker-column-members = Membros
ui-player_tracker-column-matches = Partidas
ui-player_tracker-column-sightings = Avistamentos

## ui.player_tracker.period
ui-player_tracker-period-past_hour = Última hora
ui-player_tracker-period-past_six_hours = Últimas 6 horas
ui-player_tracker-period-past_day = Últimas 24 horas
ui-player_tracker-period-past_week = Última semana
ui-player_tracker-period-past_month = Último mês
ui-player_tracker-period-all_time = Todo o período

## ui.twitch
ui-twitch-possible_name = Possível nome de stream: { $name }
ui-twitch-seen_minutes = Visto: { $minutes } minutos após o início da partida
ui-twitch-click_to_copy = Clique para copiar
ui-twitch-copied = { $name } copiado
ui-twitch-history = Visto no chat da Twitch em batalhas anteriores como { $logins }: { $count ->
    [one] { $count } batalha
   *[other] { $count } batalhas
}, a última em { $last }.
ui-twitch-history_not_now = Não visto no chat desta batalha.

## ui.renderer
ui-renderer-preparing_export = A preparar exportação...
ui-renderer-encoding = A codificar
ui-renderer-muxing = A multiplexar

## ui.renderer.advantage
ui-renderer-advantage-breakdown = Detalhamento da vantagem
ui-renderer-advantage-team_eliminated = Uma equipa foi eliminada
ui-renderer-advantage-score_projection = Projeção de pontuação
ui-renderer-advantage-fleet_power = Poder da frota
ui-renderer-advantage-strategic_threat = Ameaça estratégica
ui-renderer-advantage-total = Total
ui-renderer-advantage-hp_incomplete = Dados de HP/navios incompletos. Apenas fatores de pontuação apresentados

## ui.renderer.player_card
ui-renderer-player_card-close = Fechar
ui-renderer-pin-pin = Fixar foco
ui-renderer-pin-unpin = Soltar foco
ui-renderer-player_card-empty = Nada registado para este jogador.
ui-renderer-player_card-shows = Conteúdo do cartão
ui-renderer-player_card-events = Eventos
ui-renderer-player_card-build = Configuração
ui-renderer-player_card-build_missing = A configuração deste jogador não foi registada.
ui-renderer-player_card-build_hidden = As configurações inimigas são mostradas depois de juntar um replay da equipa deles.
ui-renderer-player_card-captain = Capitão: { $name }
ui-renderer-aim-target = A apontar para { $ship } ({ $player })
ui-renderer-aim-no_target = Nenhum navio perto do ponto de mira
ui-renderer-aim-locked = Bloqueado
ui-renderer-aim-estimated = Estimado a partir do ponto de mira
ui-renderer-aim-distance = Ponto de mira a { $km } km
ui-renderer-player_event-consumable = Usou { $consumable }
ui-renderer-player_event-support_sent = Enviou { $consumable } para { $ship } ({ $player })
ui-renderer-player_event-support_received = Recebeu { $consumable } de { $ship } ({ $player })
ui-renderer-support-from = de { $ship } ({ $player })
ui-renderer-support-remaining = faltam { $seconds } s
ui-renderer-support-no_limit = Sem limite de tempo
ui-renderer-player_event-kill = Destruiu { $ship } ({ $player })
ui-renderer-player_event-death = Destruído por { $ship } ({ $player })
ui-renderer-player_event-death_unattributed = Destruído
ui-renderer-player_event-heavy_damage = Perdeu { $hp } PV ({ $percent }%)
ui-renderer-player_event-health_left = Restam { $left } / { $max } PV
ui-renderer-player_event-cap_entered = Entrou em { $cap }
ui-renderer-player_event-cap_captured = Capturou { $cap }

## ui.renderer.context
ui-renderer-context-show_trail = Mostrar rasto
ui-renderer-context-disable_other_trails = Desativar todos os outros rastos
ui-renderer-context-ranges = Alcances
ui-renderer-context-detection = Deteção
ui-renderer-context-main_battery = Bateria principal
ui-renderer-context-secondary = Secundária
ui-renderer-context-torpedo = Torpedo
ui-renderer-context-radar = Radar
ui-renderer-context-hydro = Hidroacústica
ui-renderer-context-enable_all = Ativar todos
ui-renderer-context-disable_all = Desativar todos
ui-renderer-context-disable_other_ranges = Desativar todos os outros alcances
ui-renderer-context-enable_all_ranges = Ativar alcances de todos os navios
ui-renderer-context-realtime_armor = Mostrar blindagem em tempo real
ui-renderer-context-show_events = Mostrar eventos
ui-renderer-context-show_build = Mostrar configuração

## ui.renderer.controls
ui-renderer-controls-jump_to_start = Ir para o início
ui-renderer-controls-previous_event = Evento anterior (Shift+Left)
ui-renderer-controls-back_10s = Recuar 10s (Left)
ui-renderer-controls-forward_10s = Avançar 10s (Right)
ui-renderer-controls-next_event = Próximo evento (Shift+Right)
ui-renderer-controls-jump_to_end = Ir para o fim
ui-renderer-controls-speed = Velocidade de reprodução

## ui.renderer.settings
ui-renderer-settings-title = Definições de visualização
ui-renderer-settings-ship_settings = Definições de navios
ui-renderer-settings-trail_settings = Definições de rastos
ui-renderer-settings-map_settings = Definições do mapa
ui-renderer-settings-hud_settings = Definições do HUD
ui-renderer-settings-self_ship_ranges = Alcances do próprio navio
ui-renderer-settings-hp_bars = Barras de HP
ui-renderer-settings-armament = Armamento
ui-renderer-settings-dead_ships = Navios destruídos
ui-renderer-settings-dead_ship_names = Nomes de navios destruídos
ui-renderer-settings-player_names = Nomes dos jogadores
ui-renderer-settings-ship_ranges = Alcances dos navios
ui-renderer-settings-ship_names = Nomes dos navios
ui-renderer-settings-camera_direction = Direção das torres
ui-renderer-settings-heat_trail = Rasto térmico
ui-renderer-settings-speed_trails = Rastos de velocidade
ui-renderer-settings-dead_ship_trails = Rastos de navios destruídos
ui-renderer-settings-buildings = Edifícios
ui-renderer-settings-capture_points = Pontos de captura
ui-renderer-settings-consumables = Consumíveis
ui-renderer-settings-submarine_surveillance = Vigilância submarina
ui-renderer-settings-submarine_status = Bateria e profundidade dos submarinos
ui-renderer-settings-pingers = Impulsos de sonar dos submarinos
ui-renderer-settings-planes = Aviões
ui-renderer-settings-smoke = Fumo
ui-renderer-settings-torpedoes = Torpedos
ui-renderer-settings-tracers = Traçantes
ui-renderer-settings-battle_result = Resultado da batalha
ui-renderer-settings-buff_counters = Contadores de buff
ui-renderer-settings-chat_label = Chat
ui-renderer-settings-kill_feed = Feed de eliminações
ui-renderer-settings-score_label = Pontuação
ui-renderer-settings-score_timers = Temporizadores de pontuação
ui-renderer-settings-animations = Animações
ui-renderer-settings-team_advantage = Vantagem da equipa
ui-renderer-settings-team_rosters = Listas das equipas
ui-renderer-settings-stats_panel = Painel de estatísticas
ui-renderer-settings-timer = Temporizador
ui-renderer-settings-export_settings = Definições de exportação
ui-renderer-settings-prefer_cpu = Preferir codificador CPU
ui-renderer-settings-prefer_cpu_tooltip = Utilizar codificador por software (CPU) em vez de GPU para exportação de vídeo
ui-renderer-settings-include_pre_battle = Incluir fase pré-batalha
ui-renderer-settings-include_pre_battle_tooltip = Incluir o surgimento e a contagem decrescente antes do início da batalha no vídeo exportado
ui-renderer-settings-export_timing = Temporização do vídeo
ui-renderer-settings-export_timing_length = Ajustar à duração
ui-renderer-settings-export_timing_speed = Velocidade
ui-renderer-settings-export_timing_result_speed = Reproduz a cerca de { $speed }x
ui-renderer-settings-export_timing_result_length = O vídeo dura { $length }
ui-renderer-settings-codec = Codec
ui-renderer-settings-codec_auto = Automático
ui-renderer-settings-save_defaults = Guardar predefinições
ui-renderer-settings-save_defaults_done = Guardado como predefinição ao abrir o renderizador
ui-renderer-settings-save_defaults_failed = Não foi possível guardar as predefinições
ui-renderer-settings-event_timeline = Linha do tempo de eventos

## ui.unpacker
ui-unpacker-assets_bin = Assets.bin
ui-unpacker-loading_assets = A carregar assets.bin...
ui-unpacker-load_failed = Falha ao carregar: { $error }
ui-no_game_dir-title = Diretório do jogo não definido
ui-no_game_dir-choose = Escolher diretório do jogo
ui-no_game_dir-unpacker = Defina o diretório do World of Warships para explorar os seus ficheiros.
ui-no_game_dir-ships = Defina o diretório do World of Warships para carregar os navios.
ui-unpacker-no_game_data = Nenhum dado do jogo carregado. Defina o diretório do World of Warships nas Definições.
ui-unpacker-filter_files = Filtrar ficheiros...
ui-unpacker-search_in_files = Pesquisar em ficheiros
ui-unpacker-search_hint = Pesquisar em ficheiros...
ui-unpacker-path_filter_hint = Filtro de caminho (ex: *.xml)
ui-unpacker-queue_all_files = Colocar todos os ficheiros em fila
ui-unpacker-view_as_json = Ver como JSON
ui-unpacker-extract_as_json = Extrair como JSON
ui-unpacker-view_contents = Ver conteúdo
ui-unpacker-version = Versão:
ui-unpacker-decode_prototypes = Descodificar protótipos como JSON
ui-unpacker-decode_prototypes_tooltip = Descodificar protótipos suportados do Assets.bin (.visual, .model, .mfm) para JSON na extração
ui-unpacker-extraction_queue = Fila de extração
ui-unpacker-collapse_folders = Recolher árvore de pastas
ui-unpacker-expand_folders = Expandir árvore de pastas
ui-unpacker-clear_all = Limpar tudo
ui-unpacker-browse = Procurar
ui-unpacker-output_dir_hint = Diretório de saída...
ui-unpacker-remove_from_queue = Remover da fila
ui-unpacker-queue_folder = Colocar pasta inteira em fila
ui-unpacker-queue_file = Adicionar este ficheiro à fila
ui-unpacker-extraction_output = Extrair para
ui-unpacker-queue_empty = Marque um ficheiro ou pasta na lista para o adicionar à fila
ui-unpacker-packages = Pacotes
ui-unpacker-item_count = { $count ->
    [one] { $count } item
   *[other] { $count } itens
}
ui-unpacker-search_title = Pesquisa: { $query }
ui-unpacker-search_in = em { $source }
ui-unpacker-image_decode_failed = Não foi possível descodificar esta imagem: { $reason }
ui-unpacker-find = Procurar
ui-unpacker-find_previous = Resultado anterior
ui-unpacker-find_next = Resultado seguinte
ui-unpacker-find_close = Fechar pesquisa
ui-unpacker-find_count = { $current } de { $total }
ui-unpacker-find_none = Sem resultados
ui-unpacker-find_match_case = Diferenciar maiúsculas
ui-unpacker-queue = Fila
ui-unpacker-reveal_in_tree = Mostrar na árvore de pacotes
ui-unpacker-hit_offset = em { $offset }
ui-unpacker-queued_count = { $count } na fila
ui-unpacker-counting_files = A contar ficheiros...
ui-unpacker-extracting = A extrair { $done } de { $total }
ui-unpacker-extract_failed = A extração falhou: { $reason }
ui-unpacker-extracted = { $count ->
    [one] Extraído { $count } ficheiro
   *[other] Extraídos { $count } ficheiros
}
ui-unpacker-cancelled = Cancelado após { $count ->
    [one] { $count } ficheiro
   *[other] { $count } ficheiros
}
ui-unpacker-extract = { $count ->
    [0] Extrair
    [one] Extrair { $count } item
   *[other] Extrair { $count } itens
}
ui-unpacker-choose_directory = Escolha primeiro um diretório de destino
ui-unpacker-dump_parameters = Exportar GameParams
ui-unpacker-dump_parameters_tooltip = Exportar o GameParams.data desta build
ui-unpacker-load_a_build = Carregue primeiro uma build
ui-unpacker-parameters_written = Parâmetros gravados
ui-unpacker-save_parameters_title = Guardar parâmetros do jogo
ui-unpacker-prototype_written = Protótipo gravado
ui-unpacker-whole_tree = Árvore completa
ui-unpacker-base_only = Apenas parâmetros base

## ui.unpacker.column
ui-unpacker-column-name = Nome
ui-unpacker-column-size = Tamanho
ui-unpacker-column-type_col = Tipo

## ui.armor
ui-armor-load_settings = Carregue os dados do jogo nas Definições para utilizar o Visualizador de blindagem.
ui-armor-load_failed = Falha ao carregar dados do navio: { $error }
ui-armor-empty = Vazio
ui-armor-mirror_cameras = Espelhar câmaras
ui-armor-sync_options = Sincronizar opções
ui-armor-show_armor_by_default = Mostrar blindagem por predefinição
ui-armor-sync_tooltip = Manter a visibilidade da blindagem/casco e as sobreposições de apresentação (centro do navio, linha de água, anéis de câmara) sincronizadas em todos os painéis
ui-armor-common_settings = Definições comuns
ui-armor-tier_filter = Níveis { $lowest } a { $highest }
ui-armor-fortifications = Fortificações
ui-armor-show_hidden_ships = Mostrar navios ocultos
ui-armor-show_hidden_ships_tooltip = Listar também os navios que a lista omite, como os alugados pelo clã
ui-armor-compare_split = Comparar em novo painel
ui-armor-open_in_new_tab = Abrir em novo separador
ui-armor-export_model = Exportar modelo do navio
ui-armor-export_disclaimer = Estes modelos 3D e texturas são propriedade intelectual da Wargaming e qualquer utilização destes modelos deve estar em conformidade com as leis locais.
ui-armor-export_button = Exportar
ui-armor-hull_toggle = Casco
ui-armor-splash_tooltip = Alternar visibilidade da caixa de respingo
ui-armor-show_hidden = Mostrar ocultos
ui-armor-show_hidden_tooltip = Alternar visibilidade de painéis (possivelmente) ocultos
ui-armor-gaps = Lacunas
ui-armor-gaps_tooltip = Destacar bordas onde os painéis de blindagem não se ligam (lacunas potenciais)
ui-armor-display = Apresentação
ui-armor-marker_opacity = Opacidade dos marcadores
ui-armor-export_tooltip = Exportar modelo do navio para ficheiro OBJ
ui-armor-pen_check = Verificação de penetração
ui-armor-trajectory = Trajetória
ui-armor-trajectory_range = Distância
ui-armor-trajectory_clear = Limpar tudo
ui-armor-arc_heading = Arco { $number }
ui-armor-arc_summary = { $hits ->
    [one] { $hits } impacto
   *[other] { $hits } impactos
}, { $armor }mm a { $range } km
ui-armor-arc_delete = Eliminar este arco
ui-armor-arc_isolate_plates = Isolar placas
ui-armor-arc_isolate_plates_tooltip = Mostrar apenas as placas de blindagem atravessadas por este arco
ui-armor-arc_isolate_zones = Isolar zonas
ui-armor-arc_isolate_zones_tooltip = Mostrar todas as partes das zonas de blindagem em que este arco entrou
ui-armor-arc_simulation_caveat = Esta simulação baseia-se em dados obtidos por engenharia inversa e pode não corresponder ao cálculo balístico do jogo.
ui-armor-arc_no_shell = Nenhum projétil disparado; as placas atravessadas são mostradas sem projétil
ui-armor-arc_detonated_in = Detona dentro de { $zone }
ui-armor-arc_detonated_past_armor = Detona depois de toda a blindagem
ui-armor-arc_ricochet = Ricochete em { $plate }
ui-armor-arc_shatter = Estilhaça em { $plate }
ui-armor-arc_stopped = Parado em { $plate }
ui-armor-arc_overpen = Sobrepenetração
ui-armor-arc_overpen_unarmed = Sobrepenetração (espoleta não armada)
ui-armor-arc_plate_unknown = uma placa não registada
ui-armor-angle_good = abaixo de 30 graus
ui-armor-angle_mid = 30 a 45 graus
ui-armor-angle_bad = acima de 45 graus
ui-armor-trajectory_ship = Navio:
ui-armor-trajectory_select_ship = Selecionar navio
ui-armor-trajectory_ship_tooltip = Escolher o navio que fornece o projétil da trajetória
ui-armor-trajectory_no_ship = Adicione um navio na secção Navios para lançar trajetórias
ui-armor-trajectory_shell = Projétil:
ui-armor-trajectory_select_shell = Selecionar projétil
ui-armor-trajectory_shell_tooltip = Escolher o projétil usado nas trajetórias
ui-armor-continue_ricochet = Continuar após ricochete
ui-armor-splash_mode = Respingo
ui-armor-splash_no_data = Sem dados de respingo para este navio
ui-armor-splash_no_shells = Adicione um navio com projéteis HE/SAP à lista de comparação
ui-armor-splash_tooltip_mode = Clique na blindagem para visualizar o volume de dano de respingo HE
ui-armor-select_ship = Selecione um navio da lista
ui-armor-all_btn = Todos
ui-armor-none_btn = Nenhum
ui-armor-opaque = Opaco
ui-armor-upgrade = Melhoria:
ui-armor-camo_none = Base (nenhuma)
ui-armor-camo_group_universal = Camuflagens universais
ui-armor-camo_group_expendable = Camuflagens descartáveis
ui-armor-camo_group_other = Outras camuflagens
ui-armor-show_armor_thickness = Mostrar legenda de espessura da blindagem
ui-armor-plate_edges = Bordas das placas
ui-armor-waterline = Linha de água
ui-armor-camera_rings = Anéis de câmara
ui-armor-realtime_readout = { $health } HP  -  { $hits ->
    [one] { $hits } impacto
   *[other] { $hits } impactos
}
ui-armor-show_camera_rings = Mostrar anéis de câmara
ui-armor-camera_fov = FOV da câmara
ui-armor-camera_height = Altura da câmara
ui-armor-show_camera_zoom_path = Mostrar trajeto do zoom
ui-armor-zoom_path_regular_fov = FOV normal
ui-armor-zoom_path_max_fov = FOV máximo
ui-armor-camera_perspective = Perspetiva da câmara
ui-armor-perspective_fov = FOV de visão
ui-armor-perspective_projection = Projeção
ui-armor-perspective_proj_game = Jogo
ui-armor-perspective_proj_center = Pelo centro
ui-armor-ship_center = Centro do navio
ui-armor-grid = Grelha
ui-armor-length_marks = Marcas de comprimento
ui-armor-length_readout = Comprimento { $length }, boca { $beam }
ui-armor-length_metres = { $value } m
ui-armor-length_centimetres = { $value } cm
ui-armor-filter_options = Filtrar opções...
ui-armor-filter_zones = Filtrar zonas...
ui-armor-filter_parts = Filtrar peças...
ui-armor-tree_matches = Correspondências: { $count }
ui-armor-tree_no_matches = Sem correspondências
ui-armor-no_matching_options = Nenhuma opção corresponde ao filtro
ui-armor-opacity = Opacidade
ui-armor-opaque_hull = Casco opaco
ui-armor-lighting = Iluminação do casco
ui-armor-lighting_enabled = Ativar iluminação
ui-armor-lighting_preset_ingame = No jogo
ui-armor-lighting_preset_flat = Plana
ui-armor-lighting_preset_studio = Estúdio
ui-armor-lighting_flat = Plana (ambiente)
ui-armor-lighting_intensity = Intensidade da luz
ui-armor-lighting_azimuth = Azimute da luz
ui-armor-lighting_elevation = Elevação da luz
ui-armor-lighting_rim = Contorno
ui-armor-lighting_specular = Especular
ui-armor-lighting_shininess = Brilho
ui-armor-lighting_key_color = Cor principal
ui-armor-lighting_ambient_color = Cor ambiente
ui-armor-zero_mm_plates = Placas de 0 mm
ui-armor-armor_opacity = Opacidade da blindagem
ui-armor-ballistic_disclaimer = Os resultados balísticos são baseados em engenharia inversa/estimativas de como a simulação funciona
ui-armor-roll = Balanço
ui-armor-section = Corte
ui-armor-reset_plates = Repor placas
ui-armor-armor_options = Blindagem
ui-armor-no_ship_loaded = Nenhum navio carregado
ui-armor-lod = LOD:
ui-armor-lod_highest = 0 (máximo)
ui-armor-camouflage = Camuflagem
ui-armor-ships = Navios
ui-armor-compare = Comparar
ui-armor-compare_tooltip = Abrir um novo painel de comparação, ou clique com o botão direito num navio para o comparar
ui-armor-mirror_cameras_tooltip = Mover a câmara de todos os painéis em conjunto
ui-armor-show_armor_by_default_tooltip = Abrir os modelos com a blindagem visível em vez do casco
ui-armor-xray_highlight = Realce de raio X ao passar o cursor na vista
ui-armor-xray_always = Sempre
ui-armor-xray_while_held = Ao manter { $key } premida
ui-armor-xray_off = Desligado
ui-armor-stack_panes = Empilhar painéis
ui-armor-stack_panes_tooltip = Dispor os painéis de comparação uns por cima dos outros em vez de lado a lado
ui-armor-viewports = Vistas
ui-armor-options_panel = Painel de opções
ui-armor-options_pane = Painel { $number } de { $count }
ui-armor-splash_boxes = Caixas de respingo
ui-armor-cast_here_hint = Mantenha { $key } premido e clique para disparar um projétil aqui
ui-armor-trajectory_next_cast = Próximo disparo
ui-armor-arc_pick_hint = Clique num marcador para editar o seu arco.
ui-armor-arc_marker_tooltip = Arco { $number }. Clique para o editar. Clique com o botão direito para o remover.
ui-armor-zone_toggle_tooltip = Mostra ou oculta todas as placas desta zona. Mantenha { $key } premido para mostrar apenas esta zona.
ui-armor-mode_solo_zone = apenas zona
ui-armor-mode_cast_trajectory = disparar trajetória
ui-armor-loading_catalog = A carregar catálogo de navios...
ui-armor-legend_collapse = Recolher
ui-armor-legend_hide = Ocultar legenda
ui-armor-armor_thickness_title = Espessura da blindagem
ui-armor-initializing = A inicializar a vista 3D...
ui-armor-init_failed = Falha ao inicializar a vista de blindagem: { $reason }
ui-armor-loading_named_ship = A carregar { $ship }...
ui-armor-options = Opções

## ui.armor.compass
ui-armor-compass-north = N
ui-armor-compass-east = L
ui-armor-compass-south = S
ui-armor-compass-west = O

## ui.armor.realtime
ui-armor-realtime-incoming_fire = Fogo recebido
ui-armor-realtime-attacker_filter = Filtro de atacantes
ui-armor-realtime-all_enemies = Todos os inimigos
ui-armor-realtime-show_secondaries = Mostrar armamento secundário
ui-armor-realtime-seek_to_salvo = Ir para a salva
ui-armor-realtime-no_data = Os dados de projéteis já não estão disponíveis
ui-armor-realtime-sim_agrees = Simulação concorda
ui-armor-realtime-sim_unchecked = { $count ->
    [one] Não foi possível simular { $count } projétil
   *[other] Não foi possível simular { $count } projéteis
}
ui-armor-realtime-sim_rng_zone = Zona RNG ({ $angle } graus em { $from }-{ $to })
ui-armor-realtime-sim_disagrees = Simulação: { $sim } / Servidor: { $server }
ui-armor-realtime-no_armor_hit = Nenhuma placa de blindagem atingida
ui-armor-realtime-tracked = { $salvos ->
    [one] { $salvos } salva
   *[other] { $salvos } salvas
}, { $shells ->
    [one] { $shells } projétil registado
   *[other] { $shells } projéteis registados
}
ui-armor-realtime-nothing_landed = Ainda nada atingiu este navio
ui-armor-realtime-shells = { $count }x
ui-armor-realtime-salvo_shell = { $caliber } mm { $shell }
ui-armor-realtime-salvo_range = { $km } km
ui-armor-realtime-unknown_attacker = Navio { $id }
ui-armor-realtime-server_outcome = Servidor: { $outcome }
ui-armor-realtime-not_cast = Não é possível seguir este projétil pelo casco: o seu voo ou a posição do navio não foi registado
ui-armor-realtime-pick_hint = Clique numa salva ou num projétil para o seguir pelo casco

## ui.armor.plates
ui-armor-plates-heading = Placas atingidas ({ $count })
ui-armor-plates-arrival = { $velocity } m/s no impacto, { $time } s de voo, a cair a { $fall } deg
ui-armor-plates-overmatch = Sobrecalibre: { $penetration } mm de penetração a { $velocity } m/s
ui-armor-plates-penetrated = Penetra: { $penetration } mm contra { $effective } mm efetivos a { $velocity } m/s
ui-armor-plates-ricochet = Ricochete a { $angle } deg
ui-armor-plates-shatter = Estilhaça: { $penetration } mm contra { $effective } mm efetivos
ui-armor-plates-fuse_armed = Espoleta armada
ui-armor-plates-detonation = Detona dentro de { $zone }, { $distance } m após a placa #{ $number }
ui-armor-plates-detonation_past_armor = Detona para lá de toda a blindagem, { $distance } m após a placa #{ $number }
ui-armor-plates-flat_penetrates = { $ammo } penetra: { $penetration } mm contra { $thickness } mm
ui-armor-plates-flat_shatters = { $ammo } estilhaça: { $penetration } mm contra { $thickness } mm
ui-armor-plates-server_angle = servidor { $angle } deg

## advantage
advantage-absolute = Absoluta
advantage-strong = Forte
advantage-moderate = Moderada
advantage-weak = Fraca
renderer-roster-allies = Aliados
renderer-roster-enemies = Inimigos
renderer-roster-alive = { $alive } / { $total } vivos
renderer-roster-ping = PING { $hits }

## ui.search
ui-search-edit_value = Editar valor
ui-search-add_filter = Adicionar filtro
ui-search-pill_select = Selecionar
ui-search-pill_deselect = Desselecionar
ui-search-pill_group_all = Agrupar com e
ui-search-pill_group_any = Agrupar com ou
ui-search-pill_ungroup = Desagrupar
ui-search-pill_negate = Negar
ui-search-pill_flip_connector = Alternar e/ou
ui-search-pill_delete = Eliminar
ui-search-invalid_value = Valor de filtro inválido. Corrija-o ou prima Escape para cancelar.
ui-search-bar-context_value = Valor
ui-search-bar-context_preset = Predefinição
ui-search-bar-context_match = Partida
ui-search-bar-context_roster = Jogadores
ui-search-bar-clear_selection = Limpar seleção
ui-search-match_count_truncated = { $count }+ partidas
ui-search-outcome_win = Vitória
ui-search-outcome_loss = Derrota
ui-search-outcome_draw = Empate
ui-search-outcome_unknown = Desconhecido
ui-search-bool_true = verdadeiro
ui-search-bool_false = falso
ui-search-match_count = { $count ->
    [one] { $count } partida
   *[other] { $count } partidas
}
ui-search-row_actions_hint = Ações do replay (ou clique com o botão direito na linha)
ui-search-looking_up_values = A procurar valores...
ui-search-type_a_query = Escreva uma consulta e prima Enter
ui-search-parse_failed = Não foi possível interpretar a consulta: { $reason }
ui-search-searching = A pesquisar...
ui-search-failed = A pesquisa falhou: { $reason }
ui-search-no_matches = Sem resultados
ui-search-game_mode_gap_hint = { $count ->
    [one] { $count } partida indexada não tem o modo de jogo registado. Utilize Reindexar todos os replays nas Definições para o preencher.
   *[other] { $count } partidas indexadas não têm o modo de jogo registado. Utilize Reindexar todos os replays nas Definições para os preencher.
}
ui-search-open_missing = O ficheiro de replay já não existe
ui-search-free_text = contém "{ $text }"
ui-search-quant_any = qualquer
ui-search-quant_none = nenhum
ui-search-quant_ge = { $n } ou mais
ui-search-quant_eq = exatamente { $n }
ui-search-quant_le = no máximo { $n }
ui-search-quant_gt = mais de { $n }
ui-search-quant_lt = menos de { $n }
ui-search-quant_ne = diferente de { $n }
ui-search-scope_self = Próprio
ui-search-scope_ally = Aliado
ui-search-scope_enemy = Inimigo
ui-search-scope_div = Div

## ui.search.suggest
ui-search-suggest-preset_divmate_test_ship = Alguém na minha divisão jogou com um navio de teste
ui-search-suggest-preset_no_enemy_cv = Sem porta-aviões inimigo
ui-search-suggest-preset_all_enemies_died = Todos os inimigos morreram
ui-search-suggest-preset_high_damage_enemies = 3 ou mais inimigos acima de 100k
ui-search-suggest-preset_stream_sniper = Contém um stream sniper
ui-search-suggest-preset_i_survived = Eu sobrevivi
ui-search-suggest-preset_i_disconnected = Eu desliguei-me
ui-search-suggest-my_damage = O meu dano
ui-search-suggest-enemy_ship = Navio inimigo
ui-search-suggest-allied_ship = Navio aliado
ui-search-suggest-player_in_match = O jogador esteve na partida
ui-search-suggest-someone_in_division = Alguém na minha divisão
ui-search-suggest-scope_self = Meu
ui-search-suggest-scope_ally = Aliado
ui-search-suggest-scope_enemy = Inimigo
ui-search-suggest-scope_division = Divisão
ui-search-suggest-scope_anyone = Qualquer jogador

## ui.search.field
ui-search-field-outcome = Resultado
ui-search-field-map = Mapa
ui-search-field-class = Classe
ui-search-field-tier = Nível
ui-search-field-date = Data
ui-search-field-player_present = Jogador
ui-search-field-group = Grupo de replays
ui-search-field-stat_damage = Dano
ui-search-field-stat_kills = Eliminações
ui-search-field-stat_spotting = Avistamento
ui-search-field-stat_potential = Dano potencial
ui-search-field-stat_received = Dano recebido
ui-search-field-stat_planes_killed = Aviões abatidos
ui-search-field-stat_anti_air_damage = Dano antiaéreo
ui-search-field-stat_pr = PR
ui-search-field-rating = Rating
ui-search-field-stat_survived = Sobreviveu
ui-search-field-stat_disconnected = Desligou-se
ui-search-field-game_type = Tipo de jogo
ui-search-field-game_mode = Modo de jogo
ui-search-field-match_group = Grupo de partidas
ui-search-field-build = Build
ui-search-field-results_available = Resultados disponíveis
ui-search-field-relation = Relação
ui-search-field-division = Divisão
ui-search-field-name = Nome
ui-search-field-clan = Clã
ui-search-field-realm = Servidor
ui-search-field-ship = Navio
ui-search-field-ship_index = Índice do navio
ui-search-field-nation = Nação
ui-search-field-test_ship = Navio de teste
ui-search-field-base_credits = Créditos base
ui-search-field-gross_credits = Créditos obtidos
ui-search-field-battle_cost = Custo da batalha
ui-search-field-net_credits = Créditos líquidos
ui-search-field-ship_xp = XP do navio
ui-search-field-free_xp = XP livre
ui-search-field-stream_sniper = Stream sniper
ui-search-field-sniper_login = Utilizador Twitch do sniper

## ui.search.op
ui-search-op-contains = contém
ui-search-op-equals = é igual a
ui-search-op-not_equals = é diferente de
ui-search-op-eq = =
ui-search-op-ne = !=
ui-search-op-gt = >
ui-search-op-ge = >=
ui-search-op-lt = <
ui-search-op-le = <=
ui-search-op-is = é
ui-search-op-is_not = não é
ui-search-op-is_set = está definido
ui-search-op-is_not_set = não está definido

## ui.search.value
ui-search-value-relation_self = Próprio
ui-search-value-relation_ally = Aliado
ui-search-value-relation_enemy = Inimigo
ui-search-value-division_mine = Minha
ui-search-value-division_any = Qualquer
ui-search-value-division_none = Nenhuma
ui-search-value-class_air_carrier = Porta-aviões
ui-search-value-class_battleship = Couraçado
ui-search-value-class_cruiser = Cruzador
ui-search-value-class_destroyer = Contratorpedeiro
ui-search-value-class_submarine = Submarino
ui-search-value-class_auxiliary = Auxiliar
ui-search-value-rating_bad = Mau
ui-search-value-rating_below_average = Abaixo da média
ui-search-value-rating_average = Médio
ui-search-value-rating_good = Bom
ui-search-value-rating_very_good = Muito bom
ui-search-value-rating_great = Ótimo
ui-search-value-rating_unicum = Unicum
ui-search-value-rating_super_unicum = Super Unicum
ui-search-value-game_mode_test = Teste
ui-search-value-game_mode_standard = Padrão
ui-search-value-game_mode_singlebase = Base única
ui-search-value-game_mode_domination = Domínio
ui-search-value-game_mode_tutorial = Tutorial
ui-search-value-game_mode_megabase = Megabase
ui-search-value-game_mode_forts = Fortes
ui-search-value-game_mode_standard_domination = Domínio padrão
ui-search-value-game_mode_epicenter = Epicentro
ui-search-value-game_mode_assault_defense = Defesa de assalto
ui-search-value-game_mode_pve = PVE
ui-search-value-game_mode_arms_race = Corrida ao armamento
ui-search-value-game_mode_epicenter_ring = Anel do epicentro
ui-search-value-game_mode_anti_standard = Anti-padrão
ui-search-value-game_mode_attack_defense = Ataque e defesa
ui-search-value-game_mode_torpedo_beat = Ritmo de torpedos
ui-search-value-game_mode_team_battle_royale = Battle Royale por equipas
ui-search-value-game_mode_escape_to_portal = Fuga para o portal
ui-search-value-game_mode_domination_asymm = Domínio assimétrico
ui-search-value-game_mode_key_battle = Batalha decisiva
ui-search-value-game_mode_portal_2021 = Portal 2021
ui-search-value-game_mode_team_battle_royale_2021 = Battle Royale por equipas 2021
ui-search-value-game_mode_convoy_event = Evento de comboio
ui-search-value-game_mode_convoy_airship = Comboio de dirigível
ui-search-value-game_mode_two_teams_battle_royale = Battle Royale de duas equipas
ui-search-value-game_mode_pinata_event = Evento pinhata
ui-search-value-game_mode_respawns = Reaparecimentos
ui-search-value-game_mode_respawns_sectors = Reaparecimentos por setores

## ui.search.column
ui-search-column-date = Data
ui-search-column-map = Mapa
ui-search-column-mode = Modo
ui-search-column-ship = O seu navio
ui-search-column-result = Resultado
ui-search-column-damage = Dano
ui-search-column-kills = Eliminações
ui-search-column-pr = PR
ui-search-column-mc = CB

## ui.settings.index
ui-settings-index-heading = Índice de replays
ui-settings-index-description = O registo pesquisável de todos os replays do seu diretório
ui-settings-index-build = Criar índice
ui-settings-index-rebuild = Reindexar tudo
ui-settings-index-rebuild_hint = Lê novamente todos os replays, para corrigir linhas que uma análise anterior leu mal. Criar índice lê apenas o que falta.
ui-settings-index-progress = { $done } de { $total } lidos, { $failed } sem sucesso
ui-settings-index-progress_skipped = { $done } de { $total } lidos, { $skipped } já existentes, { $failed } sem sucesso
ui-settings-index-built = { $indexed ->
    [one] Indexado { $indexed } replay
   *[other] Indexados { $indexed } replays
}, { $failed } não puderam ser lidos
ui-settings-index-built_with_skipped = { $indexed ->
    [one] Indexado { $indexed } replay
   *[other] Indexados { $indexed } replays
}, { $skipped ->
    [one] { $skipped } já existia
   *[other] { $skipped } já existiam
}, { $failed } não puderam ser lidos

## ui.settings
ui-settings-loading = A carregar definições...
ui-settings-load_failed = Falha ao carregar as definições
ui-settings-not_set = (não definido)

## ui.settings.panel
ui-settings-panel-mcp = Servidor MCP
ui-settings-panel-local_api = API local
ui-settings-panel-open = Abrir definições
ui-settings-panel-search_placeholder = Pesquisar definições
ui-settings-panel-count = { $count ->
    [one] { $count } definição
   *[other] { $count } definições
}
ui-settings-panel-no_matches = Nenhuma definição corresponde à pesquisa
ui-settings-panel-close = Fechar definições
ui-settings-panel-in_error = { $name }: uma definição requer atenção
ui-settings-panel-general = Geral
ui-settings-panel-appearance = Aparência
ui-settings-panel-game = World of Warships
ui-settings-panel-replays = Repetições
ui-settings-panel-collaboration = Colaboração
ui-settings-panel-twitch = Twitch
ui-settings-panel-renderer = Renderizador de replays
ui-settings-panel-language_description = Idioma da interface
ui-settings-panel-data_sharing_description = O que é enviado para o ShipBuilds.com após as batalhas classificadas e aleatórias
ui-settings-panel-code_integrity_description = Se código não assinado pela Microsoft pode ser carregado nesta aplicação
ui-settings-panel-check_for_updates_description = Procurar uma versão mais recente sempre que a aplicação é iniciada
ui-settings-panel-data_folder = Pasta de dados da aplicação
ui-settings-panel-theme_description = Cores da interface. Aponte para uma opção para a pré-visualizar.
ui-settings-panel-zoom_description = Tamanho de todo o texto e controlos
ui-settings-panel-zoom = Zoom
ui-settings-panel-zoom_shortcuts = { $zoom_in } aumenta, { $zoom_out } diminui, { $reset } repõe 1x
ui-settings-panel-zoom_changed = Zoom: { $factor }x
ui-settings-panel-cache_directory = Diretório da cache
ui-settings-panel-cache_directory_description = Onde as builds em cache são guardadas
ui-settings-panel-cached_builds = Builds em cache
ui-settings-panel-current_path_description = O ficheiro de repetição aberto mais recentemente
ui-settings-panel-show_damage_dealt_bar_description = Desenhar a barra de tipos de dano por baixo do dano causado na tabela de jogadores do replay
ui-settings-panel-show_damage_received_bar_description = Desenhar a barra de tipos de dano por baixo do dano recebido na tabela de jogadores do replay
ui-settings-panel-show_nation_flags_description = Desenhar a bandeira da nação de cada navio na tabela de jogadores do replay
ui-settings-panel-auto_export_description = Escrever os dados de cada batalha num ficheiro no formato e diretório escolhidos
ui-settings-panel-display_name_description = O nome que os outros veem numa sessão
ui-settings-panel-get_token_description = Abrir uma página de início de sessão que emite um token de chat
ui-settings-panel-token = Token de início de sessão
ui-settings-panel-monitored_channel_description = Canal a observar. Deixe vazio para observar o seu.
ui-settings-panel-armor_defaults = Predefinições guardadas

## ui.settings.licenses
ui-settings-licenses-title = Sobre e licenças
ui-settings-licenses-back = Voltar às definições
ui-settings-licenses-third_party_intro = Esta aplicação contém os componentes de terceiros listados abaixo. Selecione uma entrada para mostrar os pacotes que a utilizam e o texto completo da licença.

## ui.settings.armor
ui-settings-armor-no_defaults = (sem predefinições guardadas)
ui-settings-armor-xray_highlight_description = Quando o realce de uma parte sob o cursor é visível através do que está à sua frente
ui-settings-armor-display_defaults = Predefinições de visualização
ui-settings-armor-display_defaults_description = Com o que um novo painel do Visualizador de modelos abre. Alterá-los no Visualizador de modelos guarda-os aqui.
ui-settings-armor-opacity_defaults = Predefinições de opacidade
ui-settings-armor-opacity_defaults_description = A opacidade da blindagem e da linha de água com que um novo painel do Visualizador de modelos abre
ui-settings-armor-lighting_defaults_description = Se um novo painel do Visualizador de modelos ilumina o casco e a predefinição com que a iluminação começa
ui-settings-armor-hull_all_visible = Mostrar o casco inteiro
ui-settings-armor-armor_all_visible = Mostrar toda a blindagem
ui-settings-armor-waterline_opacity = Opacidade da linha de água

## ui.app
ui-app-status_cache_checking = A verificar a cache de dados do jogo
ui-app-status_cache_validating = A validar a cache de dados do jogo
ui-app-status_cache_downloading = A transferir dados do jogo
ui-app-status_cache_planning = A consultar os dados do jogo publicados
ui-app-drop_to_load = Largue para carregar { $file }
ui-app-drop_to_list = Largue para listar as repetições em { $folder }
ui-app-drop_to_list_replays = Largue para listar { $count ->
    [one] { $count } replay
   *[other] { $count } replays
}
ui-app-drop_to_list_folders = Largue para listar os replays em { $count ->
    [one] { $count } pasta
   *[other] { $count } pastas
}
ui-app-drop_to_open_and_list = Largue para abrir { $file } e listar os replays em { $folders }
ui-app-drop_to_list_replays_and_folders = Largue para listar { $count ->
    [one] { $count } replay
   *[other] { $count } replays
} e os replays em { $folders }
ui-app-drop_folder_count = { $count ->
    [one] { $count } pasta
   *[other] { $count } pastas
}
ui-app-reading_replay = A ler { $replay }
ui-app-reading_replays = A ler { $count ->
    [one] { $count } replay
   *[other] { $count } replays
}
ui-app-status_constants_generating = A atualizar as constantes do jogo para { $version }
ui-app-worker_constants = O processo das constantes do jogo
ui-app-worker_live_match = A monitorização da batalha
ui-app-worker_replay_loader = O carregador de replays
ui-app-worker_restarting = { $worker } parou e está a reiniciar
ui-app-worker_stalled = { $worker } não está a responder
ui-app-worker_stopped = { $worker } parou
ui-app-status_indexing = A indexar replays
ui-app-status_of = { $done } de { $total }
ui-app-status_tasks = { $count ->
    [one] { $count } tarefa em curso
   *[other] { $count } tarefas em curso
}
ui-app-status_show_panel = Mostrar painel: { $panel }
ui-app-status_hide_panel = Ocultar painel: { $panel }
ui-app-panel_left = Esquerda
ui-app-panel_right = Direita
ui-app-panel_bottom = Inferior
ui-app-debug_build = Build de depuração

## ui.palette
ui-palette-title = Comandos
ui-palette-placeholder = Escreva um comando ou pesquise...
ui-palette-go_to = Ir para: { $tab }
ui-palette-advanced_search = Pesquisa avançada...
ui-palette-set_theme = Tema: { $theme }
ui-palette-games_i_died_in = Partidas em que fui afundado
ui-palette-games_i_won = Partidas que ganhei
ui-palette-send_all_replays = Enviar todos os replays para o ShipBuilds
ui-palette-send_all_replays_again = Enviar todos os replays para o ShipBuilds (ignorar o registo)
ui-palette-generate_stats_card = Gerar cartão de estatísticas a partir dos replays selecionados
ui-palette-search_players = Pesquisar jogadores...
ui-palette-my_matches_in_ship = As minhas partidas no navio...
ui-palette-open_ship_in_armor_viewer = Abrir navio no visualizador de modelos...
ui-palette-open_ship_in_shiptool = Abrir navio no ShipTool...
ui-palette-players_title = Pesquisar jogadores
ui-palette-my_ships_title = As minhas partidas no navio
ui-palette-armor_ships_title = Abrir navio no visualizador de modelos
ui-palette-shiptool_ships_title = Abrir navio no ShipTool
ui-palette-players_placeholder = Pesquisar jogadores por nome...
ui-palette-my_ships_placeholder = Pesquisar navios que jogou...
ui-palette-armor_ships_placeholder = Pesquisar qualquer navio por nome...
ui-palette-armor_ship_row = { $name } -- { $class } de nível { $tier }, { $nation }
ui-palette-back_hint = Esc: voltar
ui-palette-ships_loading = A carregar a lista de navios...
ui-palette-ships_unavailable = Sem lista de navios: { $reason }
ui-palette-matches_found = { $count ->
    [one] { $count } resultado
   *[other] { $count } resultados
}
ui-palette-sample_stats = Depuração: mostrar dados de exemplo nas Estatísticas
ui-palette-restore_stats = Depuração: mostrar dados registados nas Estatísticas

## ui.replay.hover
ui-replay-hover-ship = Navio
ui-replay-hover-map = Mapa
ui-replay-hover-mode = Modo
ui-replay-hover-blank_mode = Vazio
ui-replay-hover-played = Jogado
ui-replay-hover-stats = Estatísticas
ui-replay-hover-damage = Dano
ui-replay-hover-kills = Abates
ui-replay-hover-result = Resultado
ui-replay-hover-division = Divisão
ui-replay-hover-twitch = Chat da Twitch
ui-replay-hover-gross_credits = Créditos obtidos
ui-replay-hover-battle_cost = Custo da batalha
ui-replay-hover-net_credits = Créditos líquidos

## ui.replay.renderer
ui-replay-renderer-export_video = Exportar para vídeo
ui-replay-renderer-export_clipboard = Exportar para a área de transferência
ui-replay-renderer-export_saved = Vídeo guardado em { $path }
ui-replay-renderer-export_copied = Vídeo copiado para a área de transferência
ui-replay-renderer-export_not_written = Não foi possível exportar o vídeo: { $reason }
ui-replay-renderer-pop_out = Abrir numa janela própria
ui-replay-renderer-export_path_unusable = Não é possível escrever nessa localização
ui-replay-renderer-batch_started = A exportar { $count ->
    [one] { $count } replay
   *[other] { $count } replays
} para { $dir }
ui-replay-renderer-batch_finished = { $written ->
    [one] Exportado { $written } replay
   *[other] Exportados { $written } replays
}; { $failed } não puderam ser exportados
ui-replay-renderer-batch_all_written = { $written ->
    [one] Exportado { $written } replay
   *[other] Exportados { $written } replays
}
ui-replay-renderer-batch_copied = { $written ->
    [one] Exportado { $written } replay e colocado na área de transferência
   *[other] Exportados { $written } replays e colocados na área de transferência
}
ui-replay-renderer-batch_clipboard_failed = Não foi possível copiar os vídeos exportados para a área de transferência: { $reason }
ui-replay-renderer-draw_failed = Não foi possível desenhar a batalha: { $reason }
ui-replay-renderer-batch_progress = A exportar { $done } de { $total }: { $replay }
ui-replay-renderer-batch_stopped = A exportação para { $dir } parou devido a um erro interno: { $reason }
ui-replay-renderer-baking = A ler o replay e a percorrer a batalha...
ui-replay-renderer-failed = Não foi possível reproduzir este replay
ui-replay-renderer-play = Reproduzir
ui-replay-renderer-pause = Pausa

## ui.renderer.annotations
ui-renderer-annotations-title = Ferramentas de desenho
ui-renderer-annotations-pin = Fixar ferramentas de desenho
ui-renderer-annotations-unpin = Desafixar ferramentas de desenho
ui-renderer-annotations-undo = Anular
ui-renderer-annotations-redo = Refazer
ui-renderer-annotations-ship_hint = Procurar um navio
ui-renderer-annotations-no_ship = Nenhum navio escolhido
ui-renderer-annotations-nib = Espessura do traço
ui-renderer-annotations-thinner = Traço mais fino
ui-renderer-annotations-thicker = Traço mais grosso
ui-renderer-annotations-shortcuts_title = Atalhos de teclado
ui-renderer-annotations-shortcuts_tools = Ferramentas
ui-renderer-annotations-shortcuts_actions = Ações
ui-renderer-annotations-tool_select = Selecionar
ui-renderer-annotations-tool_arrow = Seta
ui-renderer-annotations-tool_freehand = Mão livre
ui-renderer-annotations-tool_line = Linha
ui-renderer-annotations-tool_circle = Círculo
ui-renderer-annotations-tool_rectangle = Retângulo
ui-renderer-annotations-tool_triangle = Triângulo
ui-renderer-annotations-tool_measurement = Medição
ui-renderer-annotations-tool_text = Texto
ui-renderer-annotations-tool_eraser = Borracha
ui-renderer-annotations-action_undo = Anular
ui-renderer-annotations-action_multi_select = Seleção múltipla
ui-renderer-annotations-action_stroke_width = Espessura do traço
ui-renderer-annotations-action_delete = Eliminar
ui-renderer-annotations-action_cancel = Cancelar / Desselecionar
ui-renderer-annotations-toggle_fill = Clique novamente para alternar o preenchimento
ui-renderer-annotations-clear_all = Limpar tudo
ui-renderer-annotations-edit = Editar desenho
ui-renderer-annotations-size = Tamanho
ui-renderer-annotations-color = Cor
ui-renderer-annotations-custom_ink = Cor personalizada
ui-renderer-annotations-filled = Preenchido
ui-renderer-annotations-locked = Anotações bloqueadas pelo anfitrião
ui-renderer-annotations-text = Palavras
ui-renderer-annotations-text_hint = Escreva e prima Enter
ui-renderer-annotations-text_size = Tamanho do texto
ui-renderer-annotations-smaller_text = Texto mais pequeno
ui-renderer-annotations-larger_text = Texto maior

## ui.armor.cast
ui-armor-cast-prompt = { $key }+clique no casco para adicionar um ponto de impacto
ui-armor-cast-empty = Ainda não há pontos de impacto
ui-armor-cast-miss_nothing_under_pointer = Nenhuma placa de blindagem sob o cursor
ui-armor-cast-miss_thickness_unknown = As placas deste modelo não têm uma espessura conhecida contra a qual disparar
ui-armor-cast-miss_no_plate_on_path = A trajetória do projétil a partir deste ângulo não cruza nenhuma placa de blindagem

## ui.armor.pen
ui-armor-pen-search_hint = Pesquisar navios para comparar...
ui-armor-pen-add_a_ship = Pesquise e adicione navios acima para comparar a penetração
ui-armor-pen-hover_a_plate = Passe o cursor sobre uma placa do navio para a verificar
ui-armor-pen-awaiting_plate = passe o cursor sobre uma placa
ui-armor-pen-clear_all = Limpar tudo
ui-armor-pen-remove = Remover da comparação
ui-armor-pen-firing_ship_tooltip = Usar os projéteis deste navio nas trajetórias
ui-armor-pen-use_for_trajectory = Usar para trajetória
ui-armor-pen-no_shells = { $ship } não tem projéteis de bateria principal
ui-armor-pen-ifhe = IFHE
ui-armor-pen-ifhe_tooltip = O Detonador de Inércia para Projéteis HE aumenta a penetração HE em um quarto
ui-armor-pen-ifhe_applied = IFHE aplicado: penetração HE +25%
ui-armor-pen-penetrates = penetra
ui-armor-pen-overmatches = sobrepõe a blindagem
ui-armor-pen-shatters = estilhaça
ui-armor-pen-angle_dependent = depende do ângulo
ui-armor-pen-no_data = sem dados de penetração

## ui.armor.splash
ui-armor-splash-hint = Clique na blindagem no modo de respingo para ver que zonas uma explosão atinge
ui-armor-splash-half_extent = Meia extensão da explosão: { $value } unidades do modelo
ui-armor-splash-triangles = Triângulos de blindagem na explosão: { $total }, penetrados: { $penetrated }
ui-armor-splash-no_zones = Nenhuma caixa de respingo se sobrepõe neste ponto
ui-armor-splash-zones = Zonas na explosão
ui-armor-splash-direct_hit = Impacto direto
ui-armor-splash-hp = { $value } HP
ui-armor-splash-section = Zonas de respingo

## ui.armor.export
ui-armor-export-hull = Casco
ui-armor-export-contents = Conteúdo
ui-armor-export-contents_mesh = Malha
ui-armor-export-contents_armor = Blindagem
ui-armor-export-contents_both = Malha e blindagem
ui-armor-export-lod = Detalhe da malha
ui-armor-export-lod_tooltip = 0 é o detalhe máximo. A blindagem não tem níveis de detalhe e não é afetada.
ui-armor-export-res = Resolução das texturas
ui-armor-export-res_full = Completa
ui-armor-export-res_2048 = 2048 px
ui-armor-export-res_1024 = 1024 px
ui-armor-export-res_512 = 512 px
ui-armor-export-camos = Camuflagens
ui-armor-export-camo_select_none = Não selecionar nenhuma
ui-armor-export-camo_reset = Repor predefinição
ui-armor-export-loading_details = A carregar...
ui-armor-export-size_estimate = Tamanho estimado do ficheiro: { $size }
ui-armor-export-size_breakdown = Geometria { $geometry } (exato), texturas { $textures } (estimado)
ui-armor-export-size_incomplete = Não foi possível calcular { $count ->
    [one] { $count } camuflagem
   *[other] { $count } camuflagens
}; o tamanho pode estar incompleto
ui-armor-export-exporting = A exportar { $ship }...
ui-armor-export-already_running = Já está a decorrer uma exportação
ui-armor-export-exported = { $ship } exportado
ui-armor-export-exported_with_size = { $ship } exportado ({ $size })
ui-armor-export-vehicle_not_found = Navio não encontrado
ui-armor-export-export_failed = A exportação falhou: { $error }

## ui.tactics
ui-tactics-a_peers_board = Um quadro partilhado por outra pessoa nesta sessão
ui-tactics-map = Mapa
ui-tactics-map_hint = Procurar um mapa
ui-tactics-mode = Modo
ui-tactics-pick_a_map = Escolha um mapa para desenhar
ui-tactics-drawing = A desenhar o mapa...
ui-tactics-reset_view = Repor vista
ui-tactics-add_cap = Adicionar ponto
ui-tactics-add_cap_tooltip = Colocar um ponto de captura com o próximo clique no mapa
ui-tactics-selected_cap = Ponto { $letter }
ui-tactics-cap_radius = { $km } km
ui-tactics-cap_team = Equipa
ui-tactics-cap_team_tooltip = Alternar a equipa do ponto de captura selecionado
ui-tactics-cap_letter = Letra
ui-tactics-cap_letter_tooltip = Alterar a letra do ponto de captura selecionado
ui-tactics-team_neutral = Neutro
ui-tactics-team_one = Equipa 1 (Verde)
ui-tactics-team_two = Equipa 2 (Vermelha)
ui-tactics-delete_cap = Eliminar
ui-tactics-delete_cap_tooltip = Remover o ponto de captura selecionado
ui-tactics-cap_replay_delete_tooltip = Um ponto de captura carregado de um replay não pode ser eliminado
ui-tactics-cap_narrow_tooltip = Diminuir o raio do ponto de captura selecionado
ui-tactics-cap_widen_tooltip = Aumentar o raio do ponto de captura selecionado
ui-tactics-undo_tooltip = Anular a última alteração ao quadro ({ $shortcut })
ui-tactics-redo_tooltip = Refazer a última alteração anulada ({ $shortcut } ou { $alternate })
ui-tactics-clear_caps = Limpar pontos adicionados
ui-tactics-clear_added_caps_tooltip = Remover os pontos de captura adicionados pelo utilizador
ui-tactics-preset_name = Nome do quadro
ui-tactics-preset_save = Guardar
ui-tactics-preset_delete = Eliminar
ui-tactics-reset_board = Repor quadro
ui-tactics-reset_board_tooltip = Restaurar os pontos do modo selecionado e limpar os desenhos
ui-tactics-preset_needs_a_name = Dê primeiro um nome ao quadro
ui-tactics-preset_needs_a_map = Escolha primeiro um mapa para o quadro
ui-tactics-preset_saved = { $name } guardado
ui-tactics-preset_save_failed = Não foi possível guardar o quadro: { $error }
ui-tactics-preset_load_failed = Não foi possível abrir o quadro: { $error }
ui-tactics-preset_delete_failed = Não foi possível eliminar o quadro: { $error }
ui-tactics-presets = Quadros guardados
ui-tactics-preset_open = Abrir
ui-tactics-clear_drawing = Limpar desenho
ui-tactics-scan_replays = Obter pontos a partir dos replays
ui-tactics-scan_replays_tooltip = Ler os replays para obter a disposição dos pontos de captura dos modos em que foram jogados
ui-tactics-scan_needs_game_data = Carregue primeiro uma build do jogo
ui-tactics-scan_failed = A leitura dos replays parou devido a um erro interno: { $error }
ui-tactics-scan_running = A ler replays...
ui-tactics-scan_progress = A ler replays... { $read } / { $total }
ui-tactics-scan_done = { $total ->
    [one] Lido { $total } replay
   *[other] Lidos { $total } replays
} e { $added ->
    [one] encontrada { $added } nova disposição
   *[other] encontradas { $added } novas disposições
}
ui-tactics-session_boards_full = A sessão já tem { $limit ->
    [one] { $limit } quadro aberto
   *[other] { $limit } quadros abertos
}, por isso este quadro fica no seu mapa
ui-tactics-board_not_shared = A sessão já tem { $limit ->
    [one] { $limit } quadro aberto
   *[other] { $limit } quadros abertos
}, por isso este quadro só será partilhado quando um deles fechar
ui-tactics-action_straight_arrow = Seta reta
ui-tactics-action_turn_ship = Rodar o navio a colocar
ui-tactics-action_ping = Assinalar um ponto no mapa
ui-tactics-peer_board_closed = O participante fechou o quadro tático partilhado
ui-tactics-placing = A colocar { $ship }
ui-tactics-side_friendly = Aliado
ui-tactics-side_enemy = Inimigo
ui-tactics-ink_white = Tinta branca
ui-tactics-ink_gray = Tinta cinzenta
ui-tactics-ink_red = Tinta vermelha
ui-tactics-ink_orange = Tinta laranja
ui-tactics-ink_yellow = Tinta amarela
ui-tactics-ink_green = Tinta verde
ui-tactics-ink_blue = Tinta azul
ui-tactics-ink_purple = Tinta roxa
ui-tactics-ink_pink = Tinta cor-de-rosa
ui-tactics-no_map_art = Esta build não inclui imagem para esse mapa
ui-tactics-ship_config = Configuração do navio
ui-tactics-hull = Casco
ui-tactics-hull_default = Predefinido
ui-tactics-modifiers = Modificadores
ui-tactics-concealment_expert = Perito em ocultação
ui-tactics-gun_range_mod = Mod. de alcance dos canhões
ui-tactics-secondary_range_mod = Mod. de alcance secundário
ui-tactics-ship_ranges = Círculos de alcance
ui-tactics-shape = Forma
ui-tactics-shape_size = Tamanho
ui-tactics-shape_size_km = Tamanho (km)
ui-tactics-shape_filled = Preenchida
ui-tactics-shape_smaller = Reduzir a forma
ui-tactics-shape_larger = Aumentar a forma

## ui.armor.outcome
ui-armor-outcome-penetration = Penetração
ui-armor-outcome-citadel = Cidadela
ui-armor-outcome-ricochet = Ricochete
ui-armor-outcome-shatter = Estilhaçado
ui-armor-outcome-overpenetration = Sobrepenetração
ui-armor-outcome-underwater = Subaquático
ui-armor-outcome-unknown = Não reconhecido ({ $raw })
ui-armor-outcome-stopped = Retido na blindagem

## ui.armor.sim
ui-armor-sim-overmatch_rules_out_ricochet = Overmatch, logo sem ricochete
ui-armor-sim-always_ricochet_band = Ricochete, na faixa de ricochete garantido
ui-armor-sim-ricochet_angle_too_low = Ricochete impossível, ângulo demasiado baixo

## ui.launcher
ui-launcher-rescan = Voltar a procurar
ui-launcher-add_install = Adicionar instalação...
ui-launcher-add_install_title = Diretório de instalação do World of Warships
ui-launcher-no_installs = Nenhuma instalação encontrada. Adicione uma ou instale um jogo abaixo.
ui-launcher-managed_by_steam = gerido pelo Steam
ui-launcher-checking_updates = a procurar atualizações
ui-launcher-up_to_date = Atualizado
ui-launcher-update_available = Atualização disponível: { $parts }
ui-launcher-not_installed = não instalado: { $parts }
ui-launcher-check_failed = falha ao procurar atualizações: { $error }
ui-launcher-recheck = Verificar novamente
ui-launcher-download = Transferir / Atualizar...
ui-launcher-download_title = Onde instalar a build
ui-launcher-download_hint = Uma instalação nova ocupa dezenas de GB; as atualizações delta ainda não são suportadas, pelo que uma parte alterada é transferida novamente por completo.
ui-launcher-pause = Pausa
ui-launcher-cancel = Cancelar
ui-launcher-resume = Retomar
ui-launcher-paused = Transferência em pausa; os ficheiros preparados são mantidos.
ui-launcher-installed = Instalado
ui-launcher-installed_skipped = Instalado ({ $count ->
    [one] { $count } parte delta ignorada
   *[other] { $count } partes delta ignoradas
}: ainda não suportado, transferidas mas não aplicadas)
ui-launcher-download_failed = A transferência falhou: { $error }
ui-launcher-update_in_place = Uma atualização é instalada na pasta da própria instalação. Escolha { $path } para a atualizar.
ui-launcher-cancelled = Transferência cancelada.
ui-launcher-launch_failed = Falha ao iniciar: { $error }
ui-launcher-use_for_toolkit = Usar no toolkit
ui-launcher-install_heading = Instalar um jogo
ui-launcher-install_hint = Uma instalação nova ocupa dezenas de GB.
ui-launcher-install_title = Onde instalar o jogo
ui-launcher-install = Instalar...
ui-launcher-checking_version = a verificar a versão disponível
ui-launcher-version = versão { $version }
ui-launcher-version_unreported = versão do cliente não indicada
ui-launcher-unavailable = indisponível: { $error }
ui-launcher-retry = Tentar novamente

## ui.launcher.account
ui-launcher-account-sign_in = Iniciar sessão
ui-launcher-account-add_title = Adicionar conta
ui-launcher-account-again_title = Iniciar sessão novamente
ui-launcher-account-memory_only = Sessão iniciada apenas para esta sessão. Não é guardada, pelo que terá de iniciar sessão novamente após reiniciar.
ui-launcher-account-password_note = A sua palavra-passe é enviada apenas para a Wargaming e nunca é guardada.
ui-launcher-account-realm_fixed = Região: { $realm }
ui-launcher-account-email = E-mail
ui-launcher-account-password = Palavra-passe
ui-launcher-account-code = Código de dois fatores
ui-launcher-account-code_required = É necessário o código de dois fatores.
ui-launcher-account-use_backup_code = Usar código de cópia de segurança
ui-launcher-account-submit_code = Enviar código
ui-launcher-account-captcha = Este início de sessão requer um CAPTCHA, que este iniciador ainda não consegue mostrar. Inicie sessão uma vez através do Wargaming Game Center oficial ou de wargaming.net num navegador e tente novamente.

## ui.launcher.sign_in_error
ui-launcher-sign_in_error-wrong_credentials = E-mail ou palavra-passe incorretos.
ui-launcher-sign_in_error-two_factor_required = Esta conta requer aprovação de dois fatores. Aprove o início de sessão no Wargaming Auth ou com o código enviado por e-mail e inicie sessão novamente.
ui-launcher-sign_in_error-two_factor_invalid = O código de dois fatores está incorreto ou expirou. Introduza um código novo.
ui-launcher-sign_in_error-captcha_required = A Wargaming pede um CAPTCHA. Inicie sessão uma vez no Game Center oficial ou em wargaming.net e tente novamente.
ui-launcher-sign_in_error-rate_limited = Demasiadas tentativas de início de sessão. Aguarde alguns minutos e tente novamente.
ui-launcher-sign_in_error-account_banned = Esta conta está banida.
ui-launcher-sign_in_error-network_unreachable = Não foi possível contactar a Wargaming. Verifique a ligação à Internet.
ui-launcher-sign_in_error-service_unavailable = O serviço de início de sessão da Wargaming está indisponível. Tente novamente mais tarde.
ui-launcher-sign_in_error-session_expired = A sessão guardada expirou. Inicie sessão novamente.
ui-launcher-sign_in_error-keyring_locked = O porta-chaves do sistema está bloqueado. Desbloqueie-o e inicie sessão novamente.
ui-launcher-sign_in_error-not_saved = Sessão iniciada, mas não foi possível guardá-la. Terá de iniciar sessão novamente após reiniciar.
ui-launcher-sign_in_error-unexpected = Falha ao iniciar sessão. O registo tem os detalhes.

## ui.launcher.realm
ui-launcher-realm-eu = Europa
ui-launcher-realm-na = América do Norte
ui-launcher-realm-asia = Ásia

## ui.launcher.runner
ui-launcher-runner-looking = A procurar o Proton.
ui-launcher-runner-steam_proton = { $name } do Steam
ui-launcher-runner-umu = umu-run com { $name }
ui-launcher-runner-umu_default = umu-run com UMU-Proton
ui-launcher-runner-native = O jogo é executado nativamente.
ui-launcher-runner-first_run_prefix = O primeiro arranque cria um prefixo do Wine, o que leva alguns segundos.
ui-launcher-runner-first_run_download = O primeiro arranque transfere o UMU-Proton e um runtime do Steam, cerca de 700 MB.
ui-launcher-runner-choose = Escolher uma pasta do Proton
ui-launcher-runner-automatic = Encontrar automaticamente
ui-launcher-runner-detect = Procurar novamente
ui-launcher-runner-needed = É necessário o Proton para iniciar em Linux. Instale o Steam com Proton, ou o umu-launcher.

## ui.replay.damage_share
ui-replay-damage_share-mode = Dano como parte do total do outro navio
ui-replay-damage_share-dealt = { $pct } do dano infligido por { $ship } foi para { $other }.
ui-replay-damage_share-dealt_inverse = { $pct } do dano sofrido por { $other } veio de { $ship }.
ui-replay-damage_share-received = { $pct } do dano sofrido por { $ship } veio de { $other }.
ui-replay-damage_share-received_inverse = { $pct } do dano infligido por { $other } foi para { $ship }.
ui-replay-damage_share-hold = Mantenha { $key } premido para inverter.
ui-replay-damage_share-release = Solte { $key } para voltar.

## ui.reindex
ui-reindex-context = { $count ->
    [one] Forçar reindexação
   *[other] Forçar reindexação de { $count } replays
}
ui-reindex-palette_by_version = Forçar reindexação de replays: por versão
ui-reindex-palette_all = Forçar reindexação de replays: todos
ui-reindex-versions_title = Forçar reindexação de replays: por versão
ui-reindex-versions_placeholder = Filtrar versões do jogo...
ui-reindex-version_row = { $version } -- { $count ->
    [one] { $count } replay
   *[other] { $count } replays
}
ui-reindex-no_versions = Nenhum replay listado indica uma versão do jogo
ui-reindex-confirm_title = Forçar reindexação de replays
ui-reindex-confirm_ok = Reindexar
ui-reindex-confirm_count = { $count ->
    [one] { $count } replay será lido novamente e a sua entrada de índice reescrita.
   *[other] { $count } replays serão lidos novamente e as suas entradas de índice reescritas.
}
ui-reindex-confirm_range = Jogados de { $oldest } a { $newest }.
ui-reindex-confirm_undated = { $count ->
    [one] { $count } replay a ler não tem data de batalha legível e não está nesse intervalo.
   *[other] { $count } replays a ler não têm data de batalha legível e não estão nesse intervalo.
}
ui-reindex-confirm_downloads = Os dados do jogo destas versões são transferidos primeiro:
ui-reindex-confirm_unobtainable = Não é possível obter dados do jogo para estas versões, pelo que { $count ->
    [one] o seu { $count } replay é ignorado:
   *[other] os seus { $count } replays são ignorados:
}
ui-reindex-confirm_no_cache_dir = Não está definida nenhuma pasta de cache de dados do jogo, pelo que não é possível transferir os dados do jogo destas versões e { $count ->
    [one] o seu { $count } replay é ignorado:
   *[other] os seus { $count } replays são ignorados:
}
ui-reindex-confirm_no_build = { $count ->
    [one] { $count } replay não indica build do jogo e é ignorado.
   *[other] { $count } replays não indicam build do jogo e são ignorados.
}
ui-reindex-confirm_no_version = { $count ->
    [one] { $count } replay não indica uma versão do jogo legível e é ignorado.
   *[other] { $count } replays não indicam uma versão do jogo legível e são ignorados.
}
ui-reindex-build_row = { $version } (build { $build }): { $count ->
    [one] { $count } replay
   *[other] { $count } replays
}
ui-reindex-nothing_listed = A lista não contém replays para reindexar.
ui-reindex-nothing_readable = Nenhum destes replays pode ser reindexado: não há dados do jogo disponíveis ({ $count } ignorados).
ui-reindex-no_game_data = Os replays só podem ser lidos depois de definir a pasta do jogo.
ui-reindex-busy_index = Já está a decorrer uma indexação.
ui-reindex-busy_cache = Já está a decorrer uma tarefa de dados do jogo. Tente novamente quando terminar.
ui-reindex-planning = A verificar que dados do jogo estão disponíveis...
ui-reindex-no_index = O índice de replays não está aberto, pelo que nada foi reindexado.
ui-reindex-done = { $indexed ->
    [one] { $indexed } replay reindexado
   *[other] { $indexed } replays reindexados
}; { $skipped } ignorados, { $failed } não puderam ser lidos
ui-reindex-stopped = Reindexação parada: { $indexed } reindexados, { $skipped } ignorados, { $failed } não puderam ser lidos
ui-reindex-stopped_before_reading = Reindexação parada antes de qualquer replay ser lido.

## ui.index_folder
ui-index_folder-tooltip = Indexar todos os replays desta lista que o índice de replays ainda não contém
ui-index_folder-confirm_title = Indexar replays
ui-index_folder-confirm_ok = Indexar
ui-index_folder-confirm_count = { $count ->
    [one] { $count } replay desta lista ainda não está no índice de replays e será lido e adicionado.
   *[other] { $count } replays desta lista ainda não estão no índice de replays e serão lidos e adicionados.
}
ui-index_folder-note_live = Os replays indexados são adicionados ao índice de replays lido pela Pesquisa e pelo Rastreador de jogadores.
ui-index_folder-note_folder = Os replays indexados são adicionados ao índice de replays sob a fonte própria deste diretório ({ $dir }). A Pesquisa e a lista de jogadores do Rastreador de jogadores incluem-nos. A lista de clãs do Rastreador de jogadores lê apenas os replays do próprio jogo.
ui-index_folder-nothing_listed = Esta lista não contém replays para indexar.
ui-index_folder-nothing_missing = Todos os replays desta lista já estão indexados.
ui-index_folder-unreadable_index = Não foi possível ler o índice de replays.
ui-index_folder-done = { $indexed ->
    [one] { $indexed } replay indexado
   *[other] { $indexed } replays indexados
}; { $skipped } ignorados, { $failed } não puderam ser lidos
ui-index_folder-stopped = Indexação parada: { $indexed } indexados, { $skipped } ignorados, { $failed } não puderam ser lidos
ui-index_folder-stopped_before_reading = A indexação parou antes de qualquer replay ser lido.

## ui.replay_folders
ui-replay_folders-install = Jogo
ui-replay_folders-watched = Monitorizado: replays novos e alterados aparecem aqui
ui-replay_folders-unwatched = Não monitorizado: use Atualizar para o ler novamente
ui-replay_folders-unseen = { $count ->
    [one] { $count } replay novo ou alterado desde a última visualização
   *[other] { $count } replays novos ou alterados desde a última visualização
}
ui-replay_folders-missing = Este diretório já não existe: { $dir }
ui-replay_folders-missing_hint = Será aberto aqui em cada arranque até o desafixar.
ui-replay_folders-pin = Fixar
ui-replay_folders-unpin = Desafixar
ui-replay_folders-refresh = Atualizar
ui-replay_folders-close = Fechar
ui-replay_folders-pins_unreadable = Não foi possível ler os diretórios de replays fixados.
ui-replay_folders-game_data_available = Os dados do jogo estão disponíveis para os replays listados.
ui-replay_folders-browse = Procurar...
ui-replay_folders-recent_title = Abrir diretório de replays
ui-replay_folders-recent_placeholder = Filtrar diretórios recentes...
ui-replay_folders-recent_missing = Este diretório já não existe e foi removido da lista de recentes: { $dir }
ui-replay_folders-checking = A procurar { $dir }...
ui-replay_folders-indexing = A indexar { $dir }
ui-replay_folders-indexing_in_background = Este diretório ainda está a ser indexado
ui-replay_folders-search_while_indexing = Este diretório ainda está a ser indexado, pelo que os resultados ainda não estão completos. Pesquise novamente quando terminar.
ui-replay_folders-source_failed = Não é possível indexar os replays deste diretório: { $error }
ui-replay_folders-restart_watch = Reiniciar monitorização
ui-replay_folders-watch_stopped = A monitorização de { $folder } parou: { $cause }.
ui-replay_folders-watch_restarting = Reinicia dentro de { $seconds } s (tentativa { $attempt } de { $attempts }).
ui-replay_folders-watch_gave_up = O reinício falhou { $attempts ->
    [one] { $attempts } vez
   *[other] { $attempts } vezes
} e não será tentado de novo.
ui-replay_folders-watch_restart_hint = Clique no ponto vermelho ou escolha Reiniciar monitorização no menu do separador para a reiniciar agora.
ui-replay_folders-watch_resumed = A monitorização de { $folder } foi retomada.
ui-replay_folders-watch_cause_backend = o sistema de ficheiros comunicou um erro: { $error }
ui-replay_folders-watch_cause_gone = a pasta foi movida ou removida
ui-replay_folders-watch_cause_panicked = erro interno: { $error }
ui-replay_folders-watch_cause_exited = a monitorização terminou inesperadamente
ui-replay_folders-dropped = Largados
ui-replay_folders-dropped_numbered = Largados { $number }
ui-replay_folders-dropped_count = { $count ->
    [one] { $count } replay largado
   *[other] { $count } replays largados
}
ui-replay_folders-dropped_no_source = Os replays largados são indexados com os seus próprios diretórios. Abra um diretório para o pesquisar ou indexar.
ui-replay_folders-unreadable_replay = Não foi possível ler: { $error }

## ui.models
ui-models-heading = Modelos
ui-models-loading = A carregar modelos...
ui-models-unavailable = Modelos indisponíveis
ui-models-search = Pesquisar navios e modelos...
ui-models-open = Abrir
ui-models-export = Exportar modelo
ui-models-copy_path = Copiar caminho do modelo
ui-models-path_copied = { $path } copiado
ui-models-skin_replaces = Substitui { $model } quando { $exterior } está equipado
ui-models-geometry_absent = Não existe nos ficheiros do jogo
ui-models-geometry_none = Este modelo não tem geometria
ui-models-hardpoints_tooltip = Mostrar pontos de fixação
ui-models-common = Modelos comuns

## ui.models.group
ui-models-group-gameplay = Jogo
ui-models-group-building = Edifícios
ui-models-group-character = Personagens
ui-models-group-location = Locais
ui-models-group-port = Portos
ui-models-group-style = Estilos
ui-models-group-other = Outros modelos

## ui.models.building
ui-models-building-weapon = Armas de edifícios
ui-models-building-unassigned = Edifícios não atribuídos
ui-models-building-unspecified = Edifícios sem tipo

## ui.models.misc
ui-models-misc-crane = Gruas
ui-models-misc-anchor = Âncoras
ui-models-misc-deck_fitting = Ferragens de convés
ui-models-misc-instrument = Instrumentos
ui-models-misc-propeller = Hélices
ui-models-misc-searchlight = Holofotes
ui-models-misc-boat = Botes
ui-models-misc-flag = Bandeiras
ui-models-misc-insignia = Insígnias
ui-models-misc-railing = Balaustradas
ui-models-misc-hatch = Escotilhas
ui-models-misc-ventilation = Ventilação
ui-models-misc-antenna = Antenas
ui-models-misc-weapon = Armas
ui-models-misc-stowage = Arrumação
ui-models-misc-other = Outros

## ui.models.variant
ui-models-variant-dead = Destroços
ui-models-variant-skin = Visual

## ui.models.kind
ui-models-kind-ship = Navios
ui-models-kind-gun = Canhões
ui-models-kind-director = Diretores de tiro
ui-models-kind-finder = Telémetros
ui-models-kind-radar = Radares
ui-models-kind-catapult = Catapultas
ui-models-kind-aircraft = Aeronaves
ui-models-kind-projectile = Projéteis
ui-models-kind-misc = Diversos
ui-models-kind-cap = Pontos de captura
ui-models-kind-other = Outros

## ui.models.sub_kind
ui-models-sub_kind-battleship = Couraçados
ui-models-sub_kind-cruiser = Cruzadores
ui-models-sub_kind-destroyer = Contratorpedeiros
ui-models-sub_kind-aircraft_carrier = Porta-aviões
ui-models-sub_kind-submarine = Submarinos
ui-models-sub_kind-auxiliary = Navios auxiliares
ui-models-sub_kind-main_battery = Bateria principal
ui-models-sub_kind-secondary_battery = Bateria secundária
ui-models-sub_kind-anti_aircraft = Antiaéreo
ui-models-sub_kind-torpedo_tubes = Tubos lança-torpedos
ui-models-sub_kind-depth_charge_launcher = Lançadores de cargas de profundidade
ui-models-sub_kind-missile_launcher = Lança-mísseis
ui-models-sub_kind-search_radar = Radares de busca
ui-models-sub_kind-fire_control_radar = Radares de controlo de tiro
ui-models-sub_kind-fighter = Caças
ui-models-sub_kind-bomber = Bombardeiros
ui-models-sub_kind-dive_bomber = Bombardeiros de mergulho
ui-models-sub_kind-scout = Batedores
ui-models-sub_kind-torpedo = Torpedos
ui-models-sub_kind-bomb = Bombas
ui-models-sub_kind-rocket = Foguetes
ui-models-sub_kind-depth_charge = Cargas de profundidade
ui-models-sub_kind-mine = Minas
ui-models-sub_kind-missile = Mísseis
ui-models-sub_kind-jato = Foguetes de descolagem
ui-models-sub_kind-shell = Granadas

## ui.models.part
ui-models-part-hull = Casco
ui-models-part-main_battery = Bateria principal
ui-models-part-secondaries = Secundárias
ui-models-part-anti_aircraft = AA
ui-models-part-torpedoes = Torpedos
ui-models-part-directors = Diretores de tiro
ui-models-part-finders = Telémetros
ui-models-part-radars = Radares
ui-models-part-depth_charges = Cargas de profundidade
ui-models-part-aircraft = Aeronaves
ui-models-part-other = Outros
ui-models-part-misc = Diversos

## ui.model_view
ui-model_view-thickness_from_building = Espessura de { $building }
ui-model_view-thickness_from = Espessura de { $ship } ({ $hp })
ui-model_view-thickness_unknown = Espessura desconhecida: nenhum navio monta este modelo
ui-model_view-thickness_other_ships = Outros navios
ui-model_view-export_title = Exportar modelo
ui-model_view-export_tooltip = Exportar o modelo para um ficheiro GLB
ui-model_view-part_model = Modelo: { $model }
ui-model_view-part_hardpoint = Ponto de fixação: { $hardpoint }

## ui.model_view.part_group
ui-model_view-part_group-hull = Casco
ui-model_view-part_group-main_battery = Bateria principal
ui-model_view-part_group-secondary_battery = Secundárias
ui-model_view-part_group-aa_guns = AA
ui-model_view-part_group-torpedoes = Torpedos
ui-model_view-part_group-depth_charges = Cargas de profundidade
ui-model_view-part_group-fire_control = Controlo de tiro
ui-model_view-part_group-radar = Radares
ui-model_view-part_group-missiles = Lança-mísseis
ui-model_view-part_group-decorations = Decorações
ui-model_view-part_group-misc = Diversos
ui-model_view-part_group-armor = Blindagem
ui-model_view-part_group-other = Outros

## ui.scene_problem
ui-scene_problem-cannot_show = Não é possível mostrar { $name }
ui-scene_problem-geometry_absent = A geometria deste modelo não está nos ficheiros do jogo.
ui-scene_problem-model_unreadable = Não foi possível ler os dados deste modelo. O registo contém os detalhes.
ui-scene_problem-ship_unreadable = Não foi possível ler os dados deste navio. O registo contém os detalhes.
ui-scene_problem-no_meshes = Este modelo não tem malhas.
ui-scene_problem-no_meshes_at_lod = Este modelo não tem malhas no nível de detalhe escolhido.
ui-scene_problem-no_visible_surface = Este modelo não tem nenhuma superfície visível para desenhar.
ui-scene_problem-section_stand_in = Esta secção do casco não tem geometria própria. O navio desenha esta parte do casco noutra secção.

## ui.armor.option_tabs
ui-armor-option_tabs-label = Separadores de opções
ui-armor-option_tabs-ship = Navio
ui-armor-option_tabs-layers = Camadas
ui-armor-option_tabs-analysis = Análise
ui-armor-option_tabs-configuration = Configuração
ui-armor-option_tabs-hull_parts = Partes do casco
ui-armor-option_tabs-tab_matches = { $tab }, { $count } correspondências
ui-armor-option_tabs-empty = Nada neste separador se aplica ao modelo apresentado.
ui-armor-option_tabs-no_choices = Este modelo não tem casco, módulo, camuflagem nem nível de detalhe para escolher.

## ui.armor.hidden_ship
ui-armor-hidden_ship-clan_rental = Aluguer de clã
ui-armor-hidden_ship-other_class = Não é uma classe de navio

## ui.armor.textures
ui-armor-textures-title = Texturas
ui-armor-textures-hint = O jogo lê um ficheiro na pasta res_mods da build em vez do ficheiro empacotado no mesmo caminho. Clique com o botão direito numa textura para copiar esse caminho.
ui-armor-textures-under_pointer = Sob o ponteiro: { $material }
ui-armor-textures-reading = A ler texturas...
ui-armor-textures-summary = { $materials ->
    [one] { $materials } material
   *[other] { $materials } materiais
}, { $textures ->
    [one] { $textures } textura
   *[other] { $textures } texturas
}
ui-armor-textures-no_material = Sem material
ui-armor-textures-unresolved = O caminho não está no assets.bin
ui-armor-textures-absent = Não está nos pacotes instalados
ui-armor-textures-unreadable = Não foi possível ler o cabeçalho DDS
ui-armor-textures-unknown_format = Formato não reconhecido
ui-armor-textures-details = { $format }, { $size }, { $count ->
    [one] { $count } ficheiro
   *[other] { $count } ficheiros
}, { $bytes }
ui-armor-textures-role_albedo = Albedo
ui-armor-textures-role_normal = Normal
ui-armor-textures-role_metal_gloss = Metal-brilho
ui-armor-textures-role_ambient_occlusion = Oclusão ambiente
ui-armor-textures-role_detail = Detalhe
ui-armor-textures-role_name_matched = Albedo, encontrado pelo nome do ficheiro
ui-armor-textures-copy_path = Copiar caminho
ui-armor-textures-copy_overrides = { $count ->
    [one] Copiar caminho res_mods
   *[other] Copiar { $count } caminhos res_mods
}
ui-armor-textures-paths_copied = { $count ->
    [one] { $count } caminho copiado
   *[other] { $count } caminhos copiados
}
ui-armor-textures-no_build = Os dados do jogo não foram carregados, pelo que a pasta de mods da build é desconhecida.
ui-armor-textures-show_in_unpacker = Mostrar no Extrator de recursos
ui-armor-textures-show_textures = Mostrar texturas
ui-armor-textures-extract = Extrair ficheiros...
ui-armor-textures-extract_title = Extrair ficheiros de textura para
ui-armor-textures-extracting = A extrair ficheiros de textura...
ui-armor-textures-extracted = { $count ->
    [one] { $count } ficheiro extraído
   *[other] { $count } ficheiros extraídos
} para { $folder }
ui-armor-textures-extract_failed = Não foi possível extrair os ficheiros de textura: { $reason }
ui-armor-textures-replace_title = Substituir ficheiros existentes?
ui-armor-textures-replace_description = { $count ->
    [one] { $count } destes ficheiros já está em { $folder }. A extração substitui-o.
   *[other] { $count } destes ficheiros já estão em { $folder }. A extração substitui-os.
}
ui-armor-textures-replace = Substituir

## ui.settings.mcp
ui-settings-mcp-enabled = Ativar servidor MCP
ui-settings-mcp-enabled_description = Disponibiliza replays e dados do jogo a assistentes de IA via MCP. Mostra um controlo na barra de estado.
ui-settings-mcp-start_on_launch = Iniciar com o programa
ui-settings-mcp-start_on_launch_description = Inicia o servidor ao abrir o WoWs Toolkit.
ui-settings-mcp-bind_address = Endereço de escuta
ui-settings-mcp-bind_address_description = Endereço IP de loopback em que o servidor escuta, como 127.0.0.1 ou ::1. Só este computador consegue aceder ao servidor.
ui-settings-mcp-port = Porta
ui-settings-mcp-port_description = Porta TCP onde escutar. Escolhida ao acaso na primeira ativação e mantida.
ui-settings-mcp-port_unset = Escolhida na primeira ativação
ui-settings-mcp-address_not_loopback = { $input } não é um endereço de loopback. O servidor só escuta neste computador, por exemplo em 127.0.0.1.
ui-settings-mcp-address_invalid = { $input } não é um endereço IP
ui-settings-mcp-port_invalid = { $input } não é uma porta de 1 a 65535
ui-settings-mcp-port_in_use = Outro programa está a usar esta porta. Escolha outra porta.

## ui.mcp
ui-mcp-started = Servidor MCP ativo em { $url }
ui-mcp-copy_url = Copiar URL
ui-mcp-start_failed = Não é possível iniciar o servidor MCP: { $reason }
ui-mcp-port_in_use = a porta { $port } em { $address } está a ser usada por outro programa
ui-mcp-no_watchdog = o supervisor de tarefas em segundo plano não está em execução
ui-mcp-status_running = Servidor MCP ativo em { $url }. Clique para parar.
ui-mcp-status_starting = A iniciar o servidor MCP em { $address }
ui-mcp-status_failed = O servidor MCP não arrancou. Clique para tentar de novo.
ui-mcp-status_stopped = Servidor MCP parado. Clique para iniciar.

## ui.settings.local_api
ui-settings-local_api-enabled = Ativar API local
ui-settings-local_api-enabled_description = Disponibiliza a partida atual, detalhes dos navios, traduções do jogo e replays indexados a programas neste computador através de HTTP e WebSocket. Inicia com o programa enquanto estiver ativada.
ui-settings-local_api-port = Porta
ui-settings-local_api-port_description = Porta TCP de escuta. Só este computador pode aceder à API.
ui-settings-local_api-docs = Documentação da API
ui-settings-local_api-docs_description = Endpoints, formatos de mensagem e exemplos.

## ui.local_api
ui-local_api-started = API local em execução em { $url }
ui-local_api-start_failed = Não é possível iniciar a API local: { $reason }

## ui.launcher.opt_in
ui-launcher-opt_in-setting = Ativar o iniciador do jogo
ui-launcher-opt_in-description = Jogue World of Warships a partir do toolkit no Linux, com sessão iniciada na sua conta Wargaming.
ui-launcher-opt_in-title = Ativar o iniciador do jogo?
ui-launcher-opt_in-notice_account = Ao utilizar a funcionalidade de iniciador, reconhece que esta funcionalidade não é um cenário suportado pelo programador do jogo. Está a introduzir a sua palavra-passe diretamente nesta aplicação, que, se não confiar nela, poderia ser utilizada para roubar a sua conta (embora o programador da aplicação não deseje fazê-lo).
ui-launcher-opt_in-notice_reports = Além disso, reconhece que, se utilizar esta funcionalidade, não irá comunicar erros gráficos/de fiabilidade ao programador do jogo, a menos que acredite verdadeiramente que se trata de um problema multiplataforma que NÃO afeta APENAS o Linux.
ui-launcher-opt_in-continue = Continuar
ui-launcher-opt_in-cancel = Cancelar

## ui.launcher.keyring
ui-launcher-keyring-unencrypted = A sua sessão é guardada sem encriptação na pasta de dados da aplicação, porque não está disponível nenhum fornecedor Secret Service (como GNOME Keyring, KeePassXC ou KDE Wallet).
ui-launcher-keyring-how = Como mantê-la encriptada
ui-launcher-keyring-how_detail = Instale e inicie um fornecedor Secret Service como GNOME Keyring, KeePassXC ou KDE Wallet e reinicie o toolkit. As sessões guardadas passam para lá.
ui-launcher-keyring-unlock_hint = O porta-chaves do sistema pode pedir para ser desbloqueado para que o toolkit possa ler a sua sessão guardada.

## ui.launcher.play
ui-launcher-play-play = Jogar
ui-launcher-play-play_through_steam = Jogar através do Steam
ui-launcher-play-set_up_game = Configurar o jogo
ui-launcher-play-set_up_runner = Configurar o Proton
ui-launcher-play-sign_in_again = Iniciar sessão novamente
ui-launcher-play-update = Atualizar { $size }
ui-launcher-play-updating = A atualizar { $percent }%
ui-launcher-play-updating_unknown = A atualizar
ui-launcher-play-paused = Em pausa
ui-launcher-play-starting = A iniciar...
ui-launcher-play-running = Em execução
ui-launcher-play-in_battle = Em batalha
ui-launcher-play-menu = Contas e opções do jogo

## ui.launcher.popover
ui-launcher-popover-game = World of Warships
ui-launcher-popover-no_install = Nenhuma instalação do jogo definida.
ui-launcher-popover-update_available = Atualização disponível
ui-launcher-popover-check_failed = Não foi possível procurar atualizações
ui-launcher-popover-accounts = Contas
ui-launcher-popover-no_accounts = Ainda não há contas. Adicione uma para jogar com sessão iniciada.
ui-launcher-popover-close_to_switch = Feche o jogo para mudar de conta.
ui-launcher-popover-default = Predefinida
ui-launcher-popover-ready = Pronta
ui-launcher-popover-restoring = A verificar...
ui-launcher-popover-not_saved = Não guardada
ui-launcher-popover-unencrypted = Guardada sem encriptação
ui-launcher-popover-keyring_locked = Porta-chaves bloqueado: desbloqueie-o para restaurar as sessões guardadas
ui-launcher-popover-forget = Remover
ui-launcher-popover-sign_out = Terminar sessão
ui-launcher-popover-expires_in = Expira em { $duration }
ui-launcher-popover-expired = Sessão expirada
ui-launcher-popover-expiry_unknown = Expiração desconhecida
ui-launcher-popover-make_default = Predefinir
ui-launcher-popover-account_actions = Ações da conta
ui-launcher-popover-play_anyway = Jogar mesmo assim
ui-launcher-popover-play_safe_mode = Jogar em modo de segurança
ui-launcher-popover-add_account = Adicionar conta...
ui-launcher-popover-game_settings = Definições do jogo...
ui-launcher-popover-installs = Instalações e configuração...
ui-launcher-popover-open_replay = Abrir replay no jogo...

## ui.launcher.palette
ui-launcher-palette-play = Jogar
ui-launcher-palette-play_as = Jogar como { $nickname } ({ $realm })
ui-launcher-palette-game_settings = Definições do jogo
ui-launcher-palette-add_account = Adicionar conta
ui-launcher-palette-update = Atualizar World of Warships
ui-launcher-palette-open_replay = Abrir replay no jogo

## ui.launcher.installs
ui-launcher-installs-toolkit = Diretório do jogo do toolkit
ui-launcher-installs-played = A conta predefinida joga esta
ui-launcher-installs-play_from = Jogar a partir daqui
ui-launcher-installs-update = Atualizar

## ui.launcher.wgc_login
ui-launcher-wgc_login-label = Usar o início de sessão da Wargaming
ui-launcher-wgc_login-about = Executa esta instalação do Steam com o início de sessão do toolkit em vez do Steam. As definições e os replays são mantidos separados das execuções pelo Steam. A carteira do Steam, as conquistas e o tempo de jogo não funcionam neste modo.
ui-launcher-wgc_login-steam_accounts = As contas criadas através do Steam precisam de um e-mail e de uma palavra-passe. Adicione-os primeiro na Gestão de Conta da Wargaming.
ui-launcher-wgc_login-steam_accounts_link = Como adicionar um e-mail e uma palavra-passe
ui-launcher-wgc_login-ready = Ficheiros do Game Center prontos
ui-launcher-wgc_login-fetchable = Ativar esta opção transfere os ficheiros do Game Center da WG para esta build ({ $size }).
ui-launcher-wgc_login-downloading = A transferir os ficheiros do Game Center: { $percent }%
ui-launcher-wgc_login-downloading_unknown = A transferir os ficheiros do Game Center
ui-launcher-wgc_login-checking = A procurar os ficheiros do Game Center desta build...
ui-launcher-wgc_login-needs_sign_in = Adicione primeiro uma conta Wargaming ao toolkit.
ui-launcher-wgc_login-unavailable = Indisponível para esta build: { $error }

## ui.launcher.replay
ui-launcher-replay-no_install = Nenhuma instalação tem a build { $build } do jogo. Mantenha ou instale uma cópia dessa build para ver este replay.

## ui.launcher.setup
ui-launcher-setup-title = Configurar World of Warships
ui-launcher-setup-game = Jogo
ui-launcher-setup-proton = Proton
ui-launcher-setup-accounts = Contas
ui-launcher-setup-replays = Replays
ui-launcher-setup-game_question = Que cópia do jogo deve o toolkit utilizar?
ui-launcher-setup-none_found = Não foi encontrada nenhuma instalação neste computador.
ui-launcher-setup-choose_folder = Escolher uma pasta...
ui-launcher-setup-install_new = Instalar uma nova cópia...
ui-launcher-setup-proton_explain = No Linux, o jogo é executado através do Proton: o do Steam quando o Steam está instalado, caso contrário o umu-run.
ui-launcher-setup-proton_ready = O Proton foi encontrado.
ui-launcher-setup-accounts_explain = Inicie sessão nas contas Wargaming com que joga. Jogar inicia o jogo com a conta predefinida.
ui-launcher-setup-replays_explain = O jogo elimina os replays mais antigos quando atinge este número.
ui-launcher-setup-skip = Ignorar configuração
ui-launcher-setup-back = Voltar
ui-launcher-setup-next = Seguinte
ui-launcher-setup-done = Concluído

## ui.launcher.game_settings
ui-launcher-game_settings-title = Definições do jogo
ui-launcher-game_settings-build = build { $build }
ui-launcher-game_settings-display = Ecrã
ui-launcher-game_settings-graphics = Gráficos
ui-launcher-game_settings-sound = Som
ui-launcher-game_settings-replays = Replays
ui-launcher-game_settings-locked = O jogo está em execução. Reescreve estes ficheiros ao sair, pelo que são só de leitura até lá.
ui-launcher-game_settings-footer = Escrito nos ficheiros de preferências do jogo. É mantida uma cópia de segurança.
ui-launcher-game_settings-cancel = Cancelar
ui-launcher-game_settings-save = Guardar
ui-launcher-game_settings-saved = Definições do jogo guardadas.
ui-launcher-game_settings-no_install = Nenhuma instalação do jogo definida.
ui-launcher-game_settings-window_mode = Modo de janela
ui-launcher-game_settings-windowed = Janela
ui-launcher-game_settings-borderless = Sem margens
ui-launcher-game_settings-fullscreen = Ecrã inteiro
ui-launcher-game_settings-monitor = Monitor
ui-launcher-game_settings-monitor_name = Nome do monitor
ui-launcher-game_settings-resolution = Resolução em ecrã inteiro
ui-launcher-game_settings-width = Largura
ui-launcher-game_settings-height = Altura
ui-launcher-game_settings-refresh = Taxa de atualização
ui-launcher-game_settings-display_rate = Taxa de apresentação
ui-launcher-game_settings-vsync = Sincronização vertical
ui-launcher-game_settings-ui_scale = Escala da interface
ui-launcher-game_settings-battle_fps = Limite de fotogramas em batalha
ui-launcher-game_settings-port_fps = Limite de fotogramas no porto
ui-launcher-game_settings-unlimited = Ilimitado
ui-launcher-game_settings-skip_intro = Saltar vídeo de introdução
ui-launcher-game_settings-master = Volume principal
ui-launcher-game_settings-music_port = Música no porto
ui-launcher-game_settings-music_battle = Música em batalha
ui-launcher-game_settings-preset = Predefinição
ui-launcher-game_settings-antialiasing = Antisserrilhamento
ui-launcher-game_settings-textures = Qualidade das texturas
ui-launcher-game_settings-filtering = Filtragem de texturas
ui-launcher-game_settings-shadows = Qualidade das sombras
ui-launcher-game_settings-graphics_note = Altere os gráficos no jogo. Este verifica-os em relação ao seu hardware.
ui-launcher-game_settings-replays_kept = Replays a manter
ui-launcher-game_settings-replays_kept_zero = Mantenha pelo menos um replay.
ui-launcher-game_settings-versioned = Ordenar replays por versão do jogo
ui-launcher-game_settings-replays_note = Escrito na pasta res_mods desta build. O modo de segurança não a utiliza.
ui-launcher-game_settings-absent = Não definido nos ficheiros do jogo
ui-launcher-game_settings-unrecognized = Valor desconhecido: { $value }
ui-launcher-game_settings-not_a_number = { $field }: introduza um número.

## ui.settings.launcher
ui-settings-launcher-installs = Instalações do jogo
ui-settings-launcher-installs_description = As instalações do jogo que o iniciador executa e atualiza.
ui-settings-launcher-runner = Proton (Linux)
ui-settings-launcher-runner_description = Como o jogo é executado no Linux. O Proton Experimental ou o Proton mais recente do Steam é encontrado automaticamente, caso contrário o umu-run.
ui-settings-launcher-launch_args = Argumentos de arranque
ui-settings-launcher-launch_args_description = Argumentos de linha de comandos adicionais para o jogo, um por linha.
ui-settings-launcher-environment = Ambiente
ui-settings-launcher-environment_description = Variáveis de ambiente para o jogo, KEY=VALUE, uma por linha.
ui-settings-launcher-safe_mode_args = Argumentos do modo de segurança
ui-settings-launcher-safe_mode_args_description = Argumentos adicionados ao jogar em modo de segurança, um por linha.
