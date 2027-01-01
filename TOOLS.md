# Инструменты и шаблоны MCP · 2.9.2

[98 инструментов по задачам и параметрам](docs/CATALOG.md) · [Ключи командной строки](docs/CLI.md) · [Начальная настройка](docs/START-WINDOWS.md) · [Навыки](SKILLS.md)

В `tools/list` параметры локального анализа имеют описания. Сверяйте значения с `enum` и опускайте неиспользуемые фильтры. Ошибка `analysis_batch` указывает инструмент шага.

- `search_code` по умолчанию использует smart. Для exact, regex и fts можно указать файл или папку с конечным / или без него. Для all_of передайте 2–16 разных terms без query. Поиск по строкам и `read_module` пропускают начальный BOM.
- `extract_queries` принимает русское и английское имя вида. Имя регистра включает его виртуальные таблицы.
- `metadata_summary` возвращает типы объекта в types, основания в based_on, обработчики веб-сервиса в operations[].procedure и адреса HTTP-сервиса в url_templates. В templates остаются макеты.
- `find_event_subscriptions` проверяет существование объекта до поиска общих подписок. Для `analyze_subsystems` с containing задайте полное имя object. Неизвестный объект вызывает ошибку.
- `git_history` и `git_blame` возвращают lines, offset, has_more и next_offset. Пока has_more=true, передавайте next_offset как offset.
- Если SQLite сообщает о повреждении, остановите процессы с этим индексом, перенесите указанный файл и его соседние -wal и -shm в отдельный каталог. После перезапуска сервер создаст индекс из выгрузки.

Для XML с `--index-dir` запросите у `metadata_summary` (kind=object) или `get_object_structure` раздел `section` со значением `attributes`, `tabularParts` или `values`. При первом запросе к объекту сервер заполняет отдельный файл SQLite `sections-v1-*.sqlite`. Повторные запросы читают раздел по пути и SHA-256 объекта. После правок выгрузки выполните `index_refresh`. Файлы индекса содержат открытые данные. При удалении выгрузки удалите и соответствующие файлы индекса после остановки сервера.

## Инструменты разработки 2.4–2.8

| Команда | Аргументы | Назначение |
|---|---|---|
| `generate_bsl` | mode, name, fields?, query? | Каркас procedure, function или query с установкой именованных параметров из fields |
| `generate_print_form` | name, fields | BSL для макета name с областями Шапка и Строка. Для сборки макета есть scripts/New-PrintForm.ps1 |
| `async_convert` | code | Один русскоязычный метод, прямые вызовы Вопрос и Предупреждение. Сверьте вызывающий код |
| `optimize_query` | query, context? | До 100 лексических рекомендаций со строками. context=loop для вызова в цикле. Результат требует проверки на данных |
| `managed_form_edit` | content, name, element?, field, mode, expected?, replacement? | Простое свойство field элемента name в Form.xml. element уточняет тип. set и remove сверяют expected, add дописывает свойство в конец развёрнутого узла. Проверьте порядок по схеме |
| `ordinary_form_info` | content | Form.bin в base64. Каталог и начало текстовых записей 32-битного контейнера с одиночными страницами |
| `ordinary_form_edit` | content, expected, replacement | Только уникальное простое значение в кавычках записи form. Длина UTF-8 должна совпасть. Результат content в base64 |
| `job_diagnose` | job_kind, job_id, start_date, end_date | HTTP JOB-DIAG-1. background или scheduled, UUID и местное время ГГГГ-ММ-ДДTчч:мм:сс |

### Отдельный режим execute

Требования к [HTTP-сервису и правам](README.md#исполнение-bsl-и-задания) проверяются перед отправкой. Команды доступны по HTTP в режиме execute. Результаты списков ограничены первыми limit записями в порядке платформы, по умолчанию 50.

| Команда | Аргументы | Назначение |
|---|---|---|
| `execute_bsl` | code, mode, confirm, timeout? | full для операторов, eval для выражений. Оба режима требуют confirm=true. До 65536 байт кода, ожидание 1–120 секунд |
| `list_background_jobs` | limit? | Фоновые задания |
| `list_scheduled_jobs` | limit? | Регламентные задания |
| `get_background_job` | job_id | Снимок по UUID фонового задания |
| `job_history` | job_id, limit? | Запуски по расписанию и ручные запуски БСП по ключу UUID и методу. Сначала новые, limit применяется к общей истории |
| `job_run` | job_id, confirm | Ручной запуск включённого задания по UUID через РегламентныеЗаданияСлужебный.ВыполнитьРегламентноеЗаданиеВручную БСП, confirm=true |
| `job_cancel` | job_id, confirm | Запрос отмены активного фонового задания по UUID, confirm=true. Сверьте итоговый статус. Для неактивного задания ошибка содержит состояние |

## Проверки и сценарии 2.3

| Команда | Аргументы | Назначение |
|---|---|---|
| `xml_validate` | kind, content | Проверки структуры form, skd, role, meta или cfe в памяти |
| `xml_patch` | kind, content, path, expected, replacement | Замена единственного совпадения текста по пути XML с повторной проверкой без записи |
| `workflow_check` | mode, path?, query?, field?, extension?, content?, details?, limit? | Сводка для выгрузки. debug требует path и query метода, performance требует path, impact требует query объекта и поддерживает field. В testing нужен JUnit, при details=true также SARIF. content содержит фрагмент технологического журнала |

[Настройка и примеры](README.md) · [Изменение данных](README.md#пример-безопасного-изменения)

Справочник составлен по ответам `tools/list` и `prompts/list` сервера со всеми источниками. Знак ? после имени означает необязательный аргумент. Для нескольких баз дополнительно укажите base из списка, доступного конкретной команде. Состав и ограничения зависят от подключения. Для точных типов и пределов используйте inputSchema текущего клиента.

## Анализ и сравнение в 2.0.0

[Примеры и ограничения](V2.md)

| Команда | Аргументы | Назначение |
|---|---|---|
| `analyze_query` | query | Таблицы, поля, параметры и предупреждения запроса |
| `analyze_log` | content, limit? | Сводка фрагмента технологического журнала по событиям, длительности и блокировкам |
| `diagnostic_report` | limit?, offset?, path?, rule? | Результаты bsl-analyzer из файла SARIF, выбранного оператором |
| `test_report` | limit?, mode?, offset? | Итоги YAxUnit из файла JUnit, выбранного оператором |
| `analyze_flow` | extension?, limit?, offset?, path, query | Переходы, выходы, кандидаты недостижимого кода и пустые исключения |
| `find_call_path` | extension?, from, to | Цепочка статических вызовов между методами Модуль.Метод |
| `find_dead_code` | extension?, limit?, offset? | Методы без явных входящих вызовов, кандидаты для проверки |
| `find_data_path` | extension?, from, to | Цепочка ссылок XML по полным именам объектов |
| `impact_analysis` | extension?, field?, limit?, offset?, query | Зависимости объекта и кандидаты в коде, формах и правах |
| `find_references` | extension?, limit?, offset?, query | Ссылки на идентификатор в XML и BSL |
| `get_form_handlers` | extension?, path | Обработчики событий и команды по пути к Form.xml |
| `extract_queries` | extension?, field?, limit?, offset?, path?, table? | Строковые запросы модуля, фильтр по таблице или полю |
| `get_method_structure` | extension?, limit?, offset?, path, query | Блоки, вызовы и строки метода |
| `find_calls_in_loop` | extension?, limit?, offset?, path | Вызовы внутри циклов модуля |
| `code_metrics` | extension?, limit?, offset?, path | Размер, ветвления и вложенность методов |
| `analyze_bsl` | extension?, limit?, offset?, path | Диагностика модуля и потенциально дорогие операции |
| `find_usages` | extension?, limit?, offset?, path?, query | Упоминания идентификатора без строк и комментариев |
| `go_to_definition` | extension?, limit?, offset?, path?, query | Без path используется снимок. При stale=true перечитайте файл по path. Для новых методов обновите индекс |
| `rename_preview` | extension?, limit?, offset?, path, query, replacement | Кандидаты переименования без записи |
| `infer_type` | extension?, line, path, query | Последнее явное присваивание до строки в методе |
| `git_history` | extension?, limit?, offset?, path | История индексированного модуля |
| `git_blame` | extension?, limit?, offset?, path | Авторство строк модуля |
| `compare_modules` | extension?, limit?, offset?, other, path | Построчное сравнение модулей |
| `review_changes` | extension?, limit?, offset?, path | Изменённые строки модуля относительно HEAD |
| `compare_metadata` | extension?, limit?, offset?, other, query | Различия двух объектов по именам |
| `compare_extensions` | extension, limit?, offset?, other? | Сравнение расширения с основой или вторым расширением |
| `index_refresh` | mode | Запустить обновление индекса в фоне или проверить статус |
| `analysis_start` |  | Открыть временную сессию чтения |
| `analysis_batch` | session, steps | Выполнить локальные операции в сессии |
| `analysis_result` | detail?, fields?, limit?, max_chars?, offset?, session | Страница результатов сессии |
| `analysis_end` | session | Удалить результаты сессии |
| `benchmark_query` | limit?, parameters?, query | Время одного чтения с учётом HTTP |
| `compare_query_results` | limit?, other, parameters?, query | Сравнить две упорядоченные выборки в пределах limit |
| `compare_configurations` | base, other, query?, extension?, offset?, limit? | Сравнить две выгрузки через --bases. Для query возвращает impact.base и impact.other с результатом или ошибкой каждой стороны |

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
| `find_event_subscriptions` | extension?, name, object_type? | Подписки XML на объект и его менеджер, включая определяемые типы и все объекты вида |
| `search_code` | category?, extension?, limit?, mode?, module?, namespace?, offset?, path?, query?, terms? | Поиск BSL (exact, regex, fts, smart, all_of). Результаты в rows. При has_more передайте next_offset как offset |
| `reload_dump` |  | Обновить индекс после изменения XML и состава файлов BSL |
| `index_status` | limit?, offset? | Состав индекса, время с обходом каталогов, повторное использование XML и BSL, состояние графа вызовов (graph_loaded), ошибки |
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

Кроме 11 шаблонов ниже доступны [16 навыков](SKILLS.md) с именами mcp-1c и mcp-1c-* и аргументом task. Эти же инструкции доступны через resources/list и resources/read.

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
