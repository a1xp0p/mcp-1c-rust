# Инструменты и шаблоны MCP · 1.0.0

[Настройка и примеры](README.md) · [Изменение данных](README.md#пример-безопасного-изменения)

Справочник составлен по ответам `tools/list` и `prompts/list` сервера со всеми источниками. Знак ? после имени означает необязательный аргумент. Для нескольких баз дополнительно укажите base из списка, доступного конкретной команде. Состав и ограничения зависят от подключения. Для точных типов и пределов используйте inputSchema текущего клиента.

## BSL и формы

| Команда | Аргументы | Назначение |
|---|---|---|
| `form_patterns` | selection? | Компоновка форм: document, catalog, list, processing, wizard, all |
| `bsl_syntax_help` | query | Справка BSL по русскому или английскому названию, синтаксис, параметры и пример |
| `platform_help` | limit?, offset?, query | Поиск типов, методов и свойств в локальном shcntx_ru.hbk |
| `check_bsl` | code, context? | Статические предупреждения BSL, context client или server |
| `method_calls` | extension?, limit?, offset?, path?, query | Объявления, входящие, исходящие вызовы и перехваты по имени Метод или Модуль.Метод |

## Конфигурация и подсистемы

| Команда | Аргументы | Назначение |
|---|---|---|
| `get_configuration_info` | extension? | Сведения о конфигурации 1С |
| `get_metadata_tree` | extension?, filter? | Число объектов по видам или список по точному ключу filter |
| `get_object_structure` | extension?, limit?, object_name, object_type, offset?, section?, subsystem_content_limit?, subsystem_content_offset? | Структура объекта 1С. Например Catalog или Document |
| `get_form_structure` | extension?, form_name?, limit?, object_name, object_type, offset?, section? | Структура формы 1С. Имя формы доступно для XML |
| `environment_passport` |  | Сведения об источниках и конфигурации |
| `analyze_subsystems` | action, cross_branch_only?, details?, extension?, object?, object_type?, scope? | Состав подсистем. action: containing, intersections или orphans |

## Проверка по метаданным

| Команда | Аргументы | Назначение |
|---|---|---|
| `validate_query_offline` | extension?, query | Локальная сверка запроса с метаданными, без выполнения |

## HTTP и чтение записей

| Команда | Аргументы | Назначение |
|---|---|---|
| `service_info` |  | Версия HTTP-сервиса и доступные права текущего подключения |
| `extension_inventory` |  | Список установленных расширений и версий без передачи кода |
| `read_record` | fields?, object_name, object_type, uuid | Прочитать элемент справочника или документ по UUID. fields — имена реквизитов и табличных частей. version нужна для изменений. |
| `compare_records` | fields, object_name, object_type, other_uuid, uuid | Сравнить два объекта одного типа по выбранным реквизитам |

## Изменения базы · только full

| Команда | Аргументы | Назначение |
|---|---|---|
| `create_record` | confirm, object_name, object_type, sections?, values | Создать элемент справочника или непроведённый документ. values — объект реквизитов (строка, число, булево или {type:date\|reference\|enum,value:...}), sections — объект массивов строк табличных частей. Только по явному поручению пользователя, confirm=true. |
| `update_record` | confirm, expected_version, object_name, object_type, sections?, uuid, values | Изменить перечисленные реквизиты объекта с версией из read_record. sections заменяет только переданные табличные части целиком. Требуется confirm=true. |
| `delete_record` | confirm, expected_version, object_name, object_type, uuid | Пометить объект на удаление. Объект останется в базе. Физическое удаление недоступно. Только по явному поручению, confirm=true. |

## Расширения, запросы и журнал

| Команда | Аргументы | Назначение |
|---|---|---|
| `live_extensions` | extension?, extension_module?, limit?, offset?, query? | Установленные CFE и их модули из HTTP. Для поиска укажите query, для чтения — extension_module из списка. |
| `query_package` | parameters?, protocol?, query, result_indices?, row_limit?, timeout? | query_package/1: возрастающие индексы операторов с нуля, parameters — объект типизированных значений. protocol=legacy только для локального CFE 0.10.0 |
| `get_storage_structure` | object_name, object_type | Таблицы и индексы объекта 1С |
| `count_records` | object_name, object_type, organization?, period? | Число записей Catalog или Document с фильтрами |
| `execute_query` | include_references?, limit?, parameters?, query | Чтение 1С. Один запрос ВЫБРАТЬ или SELECT |
| `validate_query` | query | Проверить синтаксис без выполнения |
| `get_event_log` | end_date?, event?, level?, limit?, start_date?, user? | Журнал регистрации 1С |

## Индекс XML и код

| Команда | Аргументы | Назначение |
|---|---|---|
| `list_extensions` |  | Вложенные расширения XML с однозначными ключами, именами и путями |
| `metadata_summary` | common_content_limit?, common_content_offset?, exchange_content_limit?, exchange_content_offset?, extension?, kind?, limit?, name?, object_type?, offset?, predefined_limit?, predefined_offset?, section?, subsystem_content_limit?, subsystem_content_offset? | Сводка XML. Укажите kind (configuration, object, subsystem), object_type и name |
| `find_event_subscriptions` | extension?, name, object_type? | Подписки на события объекта XML |
| `search_code` | category?, extension?, limit?, mode?, module?, namespace?, offset?, path?, query?, terms? | Поиск в BSL. mode: exact, regex, smart или all_of (terms) |
| `reload_dump` |  | Обновить индекс после изменения XML и состава файлов BSL |
| `index_status` | limit?, offset? | Состав индекса и ошибки XML |
| `find_object` | extension?, limit?, offset?, query | Метаданные и модули по имени, синониму, полному имени или GUID |
| `read_module` | extension?, limit?, offset?, path | Чтение BSL по path из поиска или modules. Для расширения укажите extension, offset с нуля |
| `object_dossier` | extension?, limit?, offset?, query, section? | Связи, регистры движений и СКД отчёта. Укажите полное имя или GUID |
| `role_rights` | extension?, limit?, offset?, query?, role? | Явные права и RLS. role — имя роли, query — полное имя объекта. Без query также шаблоны и настройки |
| `object_markdown` | extension?, query | Документация Markdown по полному имени или GUID |

## Локальная память

| Команда | Аргументы | Назначение |
|---|---|---|
| `memory_search` | id?, limit?, offset?, query?, scope | Чтение карточек. scope notes для базы, templates для всех баз |
| `memory_add` | kind?, scope, tags?, text, title | Новая карточка. Для templates укажите kind bsl или query |
| `memory_remove` | id, scope | Удаление по UUID в указанной области |

## Файлы проекта

| Команда | Аргументы | Назначение |
|---|---|---|
| `external_init` | kind, name, output, schema_path? | Новый проект epf или erf, для отчёта возможен schema_path к СКД |
| `external_read` | directory, path | Чтение XML или BSL проекта с SHA-256 |
| `external_edit` | content, directory, expected_sha256, output, path | Сохранить правку XML или BSL в отдельной копии проекта |
| `register_schema` | expected_sha256?, manifest_path, source_url?, version, xsd_path | Создать новый JSON-манифест локальной XSD |
| `image_grid` | input_path, output_path, spacing | Создать новый PNG с сеткой и нумерацией по PNG/JPEG |
| `help_add` | content, expected_source_sha256, language, manifest_path, mode | Создать русскую справку внешней обработки или отчёта. Только patch |

## Шаблоны для ИИ

Клиент получает текст через prompts/get. Шаблон сам не выполняет запрос и не изменяет базу.

| Имя | Аргументы | Задача |
|---|---|---|
| `review_module` | object_type, object_name | Проведи ревью модуля объекта, проверь права, блокировки и транзакции. |
| `write_posting` | document_name | Предложи алгоритм проведения документа по структуре метаданных. |
| `optimize_query` | query | Разбери запрос 1С и предложи оптимизацию с сохранением результата. |
| `explain_config` |  | Объясни назначение конфигурации по дереву метаданных и подсистемам. |
| `analyze_error` | error_text | Определи причины ошибки и предложи способы проверки. |
| `find_duplicates` | object_type, object_name | Найди дублирующуюся логику в модулях объекта. |
| `write_report` | description | Опиши структуру и запрос отчёта 1С. |
| `explain_object` | object_type, object_name | Объясни назначение, реквизиты и связи объекта. |
| `1c_query_syntax` |  | Объясни синтаксис запросов 1С с учётом виртуальных таблиц и параметров. |
| `1c_metadata_navigation` |  | Покажи порядок изучения метаданных, объектов, форм и модулей. |
| `1c_development_workflow` | task | Составь план разработки и проверок для задачи 1С. |
