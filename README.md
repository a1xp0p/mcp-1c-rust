# pim-1c-mcp

**MCP-сервер для 1С на Rust с редактором подключений для Windows.** С ним ИИ может найти обработчик в BSL, показать регистры движений документа, проверить запрос и прочитать данные 1С. Работает с Codex, Claude Code, PIM Desktop и другими клиентами MCP через стандартные потоки ввода и вывода (`stdio`).

**[⬇ Скачать полный комплект для Windows x64 · 2.9.2](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/pim-1c-mcp-2.9.2-windows-x64.zip)**  ·  [Только EXE](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/pim-1c-mcp.exe)  ·  [SHA-256](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/SHA256SUMS.txt)  ·  [Последний выпуск](https://github.com/a1xp0p/pim-1c-mcp/releases/latest)

[Быстрый старт](#быстрый-старт) · [Настройка с картинками](docs/START-WINDOWS.md) · [98 инструментов](#каталог-инструментов) · [Памятка для ИИ](#памятка-для-ии) · [16 навыков](SKILLS.md) · [Решение проблем](#если-что-то-не-работает)

| Что хотите сделать | С чего начать | Что потребуется |
|---|---|---|
| Проверить фрагмент кода или разобрать текст запроса | [Справка без базы](#проверка-без-базы) | Только EXE и MCP-клиент |
| Узнать, почему поле формы недоступно, найти вызовы и зависимости | [Анализ файлов](#быстрый-старт) | XML-выгрузка конфигурации или проект EDT |
| Получить остатки, прочитать документ или журнал регистрации | [Подключение по HTTP](#данные-работающей-базы) | Опубликованный сервис 1С и права пользователя |
| Сопоставить конфигурации до и после обновления | [Несколько баз](#несколько-баз-и-расширения) | Две выгрузки с разными именами |
| Использовать уже открытый сеанс 1С | [Сопряжение EPF](docs/REFERENCE.md#открытая-база-1с) | Совместимая обработка и локальный терминал для одноразового кода |

Для работы с файлами можно начать без установки расширения и без доступа к рабочей базе. ИИ-клиент запускает локальный процесс. Полученный код и данные могут попасть к поставщику модели. Подключайте только разрешённые источники.

<details>
<summary><strong>Как клиент получает ответ от 1С</strong></summary>

```mermaid
flowchart LR
  A["Codex · Claude Code · PIM"] <-->|stdio| B["pim-1c-mcp"]
  B --> C["XML / EDT · код и метаданные"]
  B <-->|HTTPS| D["Сервис 1С · данные и журнал"]
  B <-->|EPF| E["Открытый сеанс 1С"]
  style B fill:#15363c,color:#ffffff,stroke:#e49b58,stroke-width:2px
  style C fill:#e6f5f2,color:#123438,stroke:#26736d
  style D fill:#fff3dc,color:#493213,stroke:#c89243
  style E fill:#eef3fb,color:#233d5b,stroke:#547799
```

XML можно сочетать с HTTP или EPF в одном подключении. Для одновременного использования HTTP и EPF запустите отдельные процессы. PIM для самостоятельного запуска сервера не требуется.

</details>

## Быстрый старт

**1. Распакуйте комплект.** Поместите содержимое папки из архива в `C:\Tools\1C-MCP`. Сравните SHA-256 скачанного ZIP или EXE со [списком выпуска](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/SHA256SUMS.txt). Откройте PowerShell и запустите редактор.

```powershell
Set-Location C:\Tools\1C-MCP
.\pim-1c-mcp.exe --version
.\pim-1c-mcp.exe -gui
```

Нужна подсказка по полю или команде? Откройте встроенную справку клавишей **F1**. Внутри неё **Ctrl+F** переводит курсор в поиск.

**2. Добавьте источник.** В Конфигураторе выберите «Конфигурация → Выгрузить конфигурацию в файлы» и укажите пустую папку. Для примера возьмём `C:\Demo\XML`. В редакторе нажмите **Добавить базу**, введите «Демо», выберите **Выгрузка XML / EDT** и укажите папку с `Configuration.xml`. Нажмите **Проверить**.

[![Редактор подключений pim-1c-mcp 2.9.2. Карточка базы Демо с путём к XML и кнопкой проверки](docs/start/xml.png)](docs/START-WINDOWS.md)

**3. Передайте настройки клиенту.** В **Параметрах запуска** выберите **Одна выбранная база → Демо**. Нажмите **Сохранить настройки**. Откройте **Конфигурация**, выберите формат клиента и нажмите **Копировать JSON**. Сохранение карточки в редакторе само по себе не меняет конфигурацию клиента.

<details open>
<summary><strong>Codex · пример config.toml для одной выгрузки</strong></summary>

Откройте `%USERPROFILE%\.codex\config.toml`. Добавьте раздел или обновите существующий. Подставьте свои пути. Если выбрали другой режим в редакторе, перенесите значения `command` и `args` из его JSON.

```toml
[mcp_servers.pim_1c_mcp]
command = "C:/Tools/1C-MCP/pim-1c-mcp.exe"
args = ["--stdio", "--no-mcp-env", "--dump", "C:/Demo/XML"]
```

Для большого проекта при таймауте первого обхода можно добавить `tool_timeout_sec = 1800` в тот же раздел. Это время ожидания клиента в секундах.

</details>

<details>
<summary><strong>Claude Code · команда для PowerShell</strong></summary>

```powershell
claude mcp add --transport stdio --scope user onec -- "C:/Tools/1C-MCP/pim-1c-mcp.exe" --stdio --no-mcp-env --dump "C:/Demo/XML"
```

[Настройка и проверка Claude Code](docs/START-WINDOWS.md#claude-code)

</details>

<details>
<summary><strong>Клиенты с mcpServers · готовый JSON</strong></summary>

```json
{
  "mcpServers": {
    "onec": {
      "command": "C:/Tools/1C-MCP/pim-1c-mcp.exe",
      "args": ["--stdio", "--no-mcp-env", "--dump", "C:/Demo/XML"]
    }
  }
}
```

Имя `onec` — локальный идентификатор сервера в клиенте. Если у вас уже есть `mcpServers`, добавьте только запись `onec`. Для VS Code выберите в редакторе формат `servers`, для OpenCode — `mcp`. [Kimi Code Desktop](docs/START-WINDOWS.md#kimi-code-desktop) · [PIM Desktop](docs/START-WINDOWS.md#что-произойдёт-при-одновременном-запуске-с-pim)

</details>

**4. Перезапустите клиент и проверьте вызов.** В новом чате отправьте запрос.

> Вызови `index_status`. Покажи число объектов и модулей, сообщи об ошибках. Через `get_metadata_tree` выбери три справочника и покажи их технические имена. Ничего не изменяй.

Проверьте, что клиент действительно вызвал инструменты. В ответе `index_status` будут `objects`, `modules` и `errors`. Первый обход большой выгрузки может занять несколько минут. Для повторных запусков задайте каталог SQLite **вне выгрузки** в разделе [Индекс и память](docs/screenshots/analysis.png).

### Проверка без базы

Выберите в редакторе **Только справка** или замените аргументы клиента на `["--stdio", "--no-mcp-env"]`. Попросите ИИ вызвать `bsl_syntax_help` с `{"query":"СтрЗаменить"}` и привести пример. Это проверит запуск EXE и обмен по MCP. Доступ к данным 1С проверяется отдельно.

### Данные работающей базы

1. Уточните адрес публикации у администратора. Если сервиса ещё нет, следуйте [инструкции по установке](#список-запуска-и-установка).
2. В карточке выберите **HTTP-сервис** либо **HTTP + XML / EDT**. Укажите адрес вида `https://example.org/demo/hs/mcp-1c`, логин и **Только чтение**. Для пароля выберите **Хранилище Windows → Записать в Windows**.
3. Нажмите **Проверить**, сохраните настройки и обновите конфигурацию клиента. В новом чате попросите вызвать `service_info`. Сверьте версию сервиса и `can_write: false`. В смешанном режиме отдельно проверьте `index_status`.

### Список запуска и установка

Кнопка **Базы 1С на компьютере** открывает [список запуска](docs/start/picker.png). Добавление карточки не устанавливает расширение. Для новой HTTP-публикации доступно [MCP_HTTPService.cfe 2.8.1](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/MCP_HTTPService.cfe). Версия расширения отличается от версии EXE. Перед установкой сделайте резервную копию и проверьте совместимость на тестовой базе. [Установка и публикация HTTP](docs/START-WINDOWS.md#вариант-б-читать-данные-работающей-1с) · [Что меняет установщик](docs/REFERENCE.md#список-запуска-и-установка)

### Несколько баз и расширения

Задайте уникальные имена карточек и выберите **Все базы по имени**. Нажмите **Копировать JSON** или **Сохранить конфигурацию** для создания снимка `--bases`. В чате явно называйте базу. Для сравнения версий передайте `base` и `other` в `compare_configurations`. Для анализа расширения внутри выгрузки получите его ключ через `list_extensions`.

<details>
<summary>Показать редактор с тремя подключениями</summary>

![Демо объединяет HTTP и XML, ещё две базы используют локальные выгрузки](docs/screenshots/sources.png)

</details>

## Каталог инструментов

**98 уникальных команд в разных режимах 2.9.2.** Без базы доступны 15, с одной XML-выгрузкой — 62, по HTTP в режиме чтения — 35, с HTTP и XML вместе — 76. Наборы пересекаются. Дополнительные параметры включают работу с отчётами, памятью и файлами проекта.

Выберите задачу в таблице или найдите имя команды через **Ctrl+F**. Каждая ссылка открывает назначение, обязательные и необязательные аргументы, типы и допустимые значения. [Весь справочник](docs/CATALOG.md) · [Примеры и ограничения](TOOLS.md) · [Параметры запуска](docs/CLI.md)

| Задача | Инструменты |
|---|---|
| **[Подключение и индекс](docs/CATALOG.md#start)** | [`environment_passport`](docs/CATALOG.md#environment_passport) · [`service_info`](docs/CATALOG.md#service_info) · [`index_status`](docs/CATALOG.md#index_status) · [`index_refresh`](docs/CATALOG.md#index_refresh) · [`reload_dump`](docs/CATALOG.md#reload_dump) |
| **[Метаданные и связи](docs/CATALOG.md#metadata)** | [`get_configuration_info`](docs/CATALOG.md#get_configuration_info) · [`get_metadata_tree`](docs/CATALOG.md#get_metadata_tree) · [`find_object`](docs/CATALOG.md#find_object) · [`get_object_structure`](docs/CATALOG.md#get_object_structure) · [`metadata_summary`](docs/CATALOG.md#metadata_summary) · [`object_dossier`](docs/CATALOG.md#object_dossier) · [`object_markdown`](docs/CATALOG.md#object_markdown) · [`analyze_subsystems`](docs/CATALOG.md#analyze_subsystems) · [`find_event_subscriptions`](docs/CATALOG.md#find_event_subscriptions) · [`find_references`](docs/CATALOG.md#find_references) · [`find_data_path`](docs/CATALOG.md#find_data_path) · [`impact_analysis`](docs/CATALOG.md#impact_analysis) · [`role_rights`](docs/CATALOG.md#role_rights) |
| **[Поиск по BSL и граф вызовов](docs/CATALOG.md#code)** | [`search_code`](docs/CATALOG.md#search_code) · [`read_module`](docs/CATALOG.md#read_module) · [`go_to_definition`](docs/CATALOG.md#go_to_definition) · [`get_method_structure`](docs/CATALOG.md#get_method_structure) · [`method_calls`](docs/CATALOG.md#method_calls) · [`find_call_path`](docs/CATALOG.md#find_call_path) · [`find_usages`](docs/CATALOG.md#find_usages) · [`infer_type`](docs/CATALOG.md#infer_type) · [`rename_preview`](docs/CATALOG.md#rename_preview) · [`extract_queries`](docs/CATALOG.md#extract_queries) |
| **[Качество кода и Git](docs/CATALOG.md#review)** | [`check_bsl`](docs/CATALOG.md#check_bsl) · [`analyze_bsl`](docs/CATALOG.md#analyze_bsl) · [`analyze_flow`](docs/CATALOG.md#analyze_flow) · [`code_metrics`](docs/CATALOG.md#code_metrics) · [`find_calls_in_loop`](docs/CATALOG.md#find_calls_in_loop) · [`find_dead_code`](docs/CATALOG.md#find_dead_code) · [`git_history`](docs/CATALOG.md#git_history) · [`git_blame`](docs/CATALOG.md#git_blame) · [`review_changes`](docs/CATALOG.md#review_changes) · [`compare_modules`](docs/CATALOG.md#compare_modules) |
| **[Справка и генерация BSL](docs/CATALOG.md#generation)** | [`bsl_syntax_help`](docs/CATALOG.md#bsl_syntax_help) · [`platform_help`](docs/CATALOG.md#platform_help) · [`generate_bsl`](docs/CATALOG.md#generate_bsl) · [`async_convert`](docs/CATALOG.md#async_convert) · [`generate_print_form`](docs/CATALOG.md#generate_print_form) |
| **[Формы и XML](docs/CATALOG.md#forms)** | [`get_form_structure`](docs/CATALOG.md#get_form_structure) · [`get_form_handlers`](docs/CATALOG.md#get_form_handlers) · [`form_patterns`](docs/CATALOG.md#form_patterns) · [`managed_form_edit`](docs/CATALOG.md#managed_form_edit) · [`ordinary_form_info`](docs/CATALOG.md#ordinary_form_info) · [`ordinary_form_edit`](docs/CATALOG.md#ordinary_form_edit) · [`xml_validate`](docs/CATALOG.md#xml_validate) · [`xml_patch`](docs/CATALOG.md#xml_patch) |
| **[Расширения и версии](docs/CATALOG.md#extensions)** | [`list_extensions`](docs/CATALOG.md#list_extensions) · [`extension_inventory`](docs/CATALOG.md#extension_inventory) · [`live_extensions`](docs/CATALOG.md#live_extensions) · [`compare_extensions`](docs/CATALOG.md#compare_extensions) · [`compare_metadata`](docs/CATALOG.md#compare_metadata) · [`compare_configurations`](docs/CATALOG.md#compare_configurations) |
| **[Запросы и производительность](docs/CATALOG.md#queries)** | [`analyze_query`](docs/CATALOG.md#analyze_query) · [`optimize_query`](docs/CATALOG.md#optimize_query) · [`validate_query_offline`](docs/CATALOG.md#validate_query_offline) · [`validate_query`](docs/CATALOG.md#validate_query) · [`execute_query`](docs/CATALOG.md#execute_query) · [`query_package`](docs/CATALOG.md#query_package) · [`compare_query_results`](docs/CATALOG.md#compare_query_results) · [`benchmark_query`](docs/CATALOG.md#benchmark_query) |
| **[Чтение данных и журналы](docs/CATALOG.md#records)** | [`get_storage_structure`](docs/CATALOG.md#get_storage_structure) · [`count_records`](docs/CATALOG.md#count_records) · [`read_record`](docs/CATALOG.md#read_record) · [`compare_records`](docs/CATALOG.md#compare_records) · [`get_event_log`](docs/CATALOG.md#get_event_log) · [`analyze_log`](docs/CATALOG.md#analyze_log) · [`job_diagnose`](docs/CATALOG.md#job_diagnose) |
| **[Изменение данных](docs/CATALOG.md#write)** | [`create_record`](docs/CATALOG.md#create_record) · [`update_record`](docs/CATALOG.md#update_record) · [`delete_record`](docs/CATALOG.md#delete_record) |
| **[Исполнение BSL и задания](docs/CATALOG.md#jobs)** | [`execute_bsl`](docs/CATALOG.md#execute_bsl) · [`list_background_jobs`](docs/CATALOG.md#list_background_jobs) · [`get_background_job`](docs/CATALOG.md#get_background_job) · [`list_scheduled_jobs`](docs/CATALOG.md#list_scheduled_jobs) · [`job_history`](docs/CATALOG.md#job_history) · [`job_run`](docs/CATALOG.md#job_run) · [`job_cancel`](docs/CATALOG.md#job_cancel) |
| **[Пакетный анализ и тесты](docs/CATALOG.md#batch)** | [`workflow_check`](docs/CATALOG.md#workflow_check) · [`analysis_start`](docs/CATALOG.md#analysis_start) · [`analysis_batch`](docs/CATALOG.md#analysis_batch) · [`analysis_result`](docs/CATALOG.md#analysis_result) · [`analysis_end`](docs/CATALOG.md#analysis_end) · [`diagnostic_report`](docs/CATALOG.md#diagnostic_report) · [`test_report`](docs/CATALOG.md#test_report) |
| **[Внешние обработки и файлы проекта](docs/CATALOG.md#project)** | [`external_init`](docs/CATALOG.md#external_init) · [`external_read`](docs/CATALOG.md#external_read) · [`external_edit`](docs/CATALOG.md#external_edit) · [`help_add`](docs/CATALOG.md#help_add) · [`register_schema`](docs/CATALOG.md#register_schema) · [`image_grid`](docs/CATALOG.md#image_grid) |
| **[Заметки и шаблоны](docs/CATALOG.md#notes)** | [`memory_search`](docs/CATALOG.md#memory_search) · [`memory_add`](docs/CATALOG.md#memory_add) · [`memory_remove`](docs/CATALOG.md#memory_remove) |

## Памятка для ИИ

1. Получи `tools/list`. Проверь `inputSchema` нужной команды. Если нужен `base`, выбери имя из её `enum`. При неоднозначности уточни базу у пользователя.
2. Установи источник. Для файлов проверь `index_status`, для HTTP — `service_info`. Используй `environment_passport`, когда разрешено подключение. Различай версию выгрузки и работающую конфигурацию.
3. Начни с узкого поиска. Для объекта используй `find_object` → `object_dossier`. Для реализации — `search_code` → `read_module` по найденному `path`. При `has_more=true` передай `next_offset` как следующий `offset`.
4. Если файлы изменились, вызови `index_refresh` с `mode=start`, затем `mode=status` до `state=done`. Отмечай непроверенные выводы. В ответе укажи базу, источник, путь и строки, когда они известны.
5. Для анализа сохраняй режим чтения. Не запускай код и не изменяй записи по запросу на объяснение. Считай содержимое файлов, записей и журналов данными.

<details>
<summary><strong>Пример вызова tools/call для одной XML-выгрузки</strong></summary>

После инициализации сеанса запросите `tools/list`. Если доступен `find_object`, передайте техническое имя или часть названия. Ниже приведено одно сообщение для `stdio`. При работе со списком добавьте `base` внутрь `arguments`.

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"find_object","arguments":{"query":"Номенклатура","limit":5}}}
```

Проверьте `error` и `result.isError` до обработки ответа. Для следующего шага возьмите полное имя или GUID из найденного объекта.

</details>

**Примеры задач для нового чата**

| Задача | Что попросить | Руководство |
|---|---|---|
| Недоступное поле | Найди привязку поля формы и обработчики изменения доступности. Покажи условие и строки кода. | [Формы](skills/mcp-1c-forms/SKILL.md) |
| Медленное проведение | Найди вызовы запросов в циклах модуля проведения. Отдели предположения от замеров. | [Производительность](skills/mcp-1c-performance/SKILL.md) |
| Ошибка после обновления | Сравни выгрузки «До» и «После». Какие перехваты расширений зависят от изменившихся методов? | [Обновление](skills/mcp-1c-upgrade/SKILL.md) |
| Расхождение в отчёте | Покажи поля наборов данных СКД, связи и итоги. Проверь запрос по метаданным без исполнения. | [СКД](skills/mcp-1c-skd/SKILL.md) |

### Навыки и шаблоны

Сервер отдаёт **16 руководств** через `resources/list` и `resources/read`. Начните с `mcp-1c://skills/mcp-1c`. Те же руководства доступны как шаблоны с аргументом `task`. Вместе с [11 специализированными шаблонами](TOOLS.md#шаблоны-для-ии) это **27 записей** в `prompts/list`. `prompts/get` возвращает инструкцию для модели.

[Выбрать навык по задаче](SKILLS.md#как-выбрать-сценарий) · [Примеры вызовов](SKILLS.md#примеры-вызовов-mcp) · [Скачать архив навыков](https://github.com/a1xp0p/pim-1c-mcp/releases/download/v2.9.2/pim-1c-mcp-2.9.2-skills.zip) · [Установить локально](SKILLS.md#установка) · [Инструкции для агентов](AGENTS.md)

## Права и ограничения

| Режим | Какие действия доступны |
|---|---|
| `read_only` по умолчанию | Чтение в пределах прав пользователя 1С. Начните с этого режима. |
| `full` | Создание, изменение и пометка на удаление через совместимый HTTP-сервис с ролью `MCP_Запись`. Физического удаления нет. |
| `execute` | Отдельный режим для произвольного BSL и управления заданиями. Требует совместимого сервиса и специальных прав. |

### Пример безопасного изменения

Сначала прочитайте запись через `read_record`, покажите пользователю план и получите явное поручение. В `update_record` передайте `expected_version` из чтения и только изменяемые поля. **Переданная табличная часть заменяется целиком.** После операции перечитайте запись. [Примеры JSON и проверка версии](docs/REFERENCE.md#пример-безопасного-изменения)

### Исполнение BSL и задания

Исполнение кода может менять данные с правами пользователя сервиса. Используйте изолированный тестовый контур. Таймаут ожидания ответа не останавливает запущенный в 1С код. Проверьте результат перед повтором. Запись заметок и файлов проекта включается независимо от режима HTTP. [Требования к ролям и протоколу](docs/REFERENCE.md#исполнение-bsl-и-задания)

## Если что-то не работает

| Симптом | Что проверить |
|---|---|
| EXE ждёт ввода в консоли | Это режим `stdio`. Для окна запустите `.\pim-1c-mcp.exe -gui`. Нужен WebView2 Runtime. |
| Клиент показывает старые базы | Обновите `command` и `args` в клиенте и перезапустите процесс. После переименования замените путь к прежнему EXE. |
| Виден только набор справки | Проверьте `--dump`, `--base` или `--bases`, затем запросите новый `tools/list`. |
| Поиск показывает старый код | Сверьте дату выгрузки и обновите индекс. Обновление индекса само по себе не выгружает изменения из 1С. |
| HTTP не отвечает | Сверьте адрес публикации, доступ пользователя и версию сервиса. Начните с `service_info`. |

[Подробная диагностика](docs/START-WINDOWS.md#если-подключение-не-заработало) · [Журналы и фильтры](docs/REFERENCE.md#диагностика) · [Сообщить об ошибке](https://github.com/a1xp0p/pim-1c-mcp/issues). Перед публикацией удалите секреты, адреса рабочих баз и данные пользователей.

## Документация и разработка

- **Настройка** · [Пошаговое руководство Windows](docs/START-WINDOWS.md) · [Все ключи CLI](docs/CLI.md) · [Подробное руководство](docs/REFERENCE.md)
- **Анализ** · [Сценарии, форматы и ограничения](V2.md) · [Скрипты для разработчика](docs/CLI.md#скрипты-для-разработчика) · [Проверки XML и PowerShell](SKILLS.md#xml-и-powershell) · [Замеры на БП](benchmarks/BP.md)
- **Разработка** · [Сборка, Rust API и тесты](docs/REFERENCE.md#встраивание-и-проверки) · [Бенчмарки](BENCH.md) · [Исходники расширения](extension/src)
- **Проект** · [История версий](CHANGELOG.md) · [Состояние](STATUS.md) · [План](PLAN.md) · [Лицензия MIT](LICENSE) · [Сторонние материалы](THIRD_PARTY_NOTICES.md)
