<a name="catalog"></a>

# Справочник 98 инструментов MCP · 2.9.2

[README](../README.md) · [Подключение](START-WINDOWS.md) · [Ключи запуска](CLI.md) · [Примеры и ограничения](../TOOLS.md) · [Навыки](../SKILLS.md)

Имена, типы и ограничения получены из `tools/list` Windows x64 в нескольких профилях. Для реального вызова проверьте `inputSchema` текущего процесса. Указанные условия показывают, как получить инструмент. Для HTTP результат также зависит от версии сервиса и прав пользователя.

**Как читать таблицы.** Жирным отмечены обязательные аргументы. Остальные можно опустить. В режиме `--bases` проверяйте дополнительное поле `base` и выбирайте значение из `enum` именно этой команды. Параметры отдельных источников могут различаться. В списках с `has_more=true` запрашивайте следующую страницу через `offset=next_offset`.

**Открытый сеанс EPF.** В версии 2.9.2 из набора HTTP для чтения исключены `service_info`, `job_diagnose`, `extension_inventory`, `read_record`, `compare_records`, `query_package` и `live_extensions`. Фактические возможности зависят от обработки.

[Подключение и индекс](#start) · [Метаданные и связи](#metadata) · [Поиск по BSL и граф вызовов](#code) · [Качество кода и Git](#review) · [Справка и генерация BSL](#generation) · [Формы и XML](#forms) · [Расширения и версии](#extensions) · [Запросы и производительность](#queries) · [Чтение данных и журналы](#records) · [Изменение данных](#write) · [Исполнение BSL и задания](#jobs) · [Пакетный анализ и тесты](#batch) · [Внешние обработки и файлы проекта](#project) · [Заметки и шаблоны](#notes)

<a name="start"></a>

## Подключение и индекс

Какие источники видит агент и когда нужно обновить снимок?

[`environment_passport`](#environment_passport) · [`service_info`](#service_info) · [`index_status`](#index_status) · [`index_refresh`](#index_refresh) · [`reload_dump`](#reload_dump)

### environment_passport

**XML / EDT или HTTP** · Сведения об источниках и конфигурации

В одиночном подключении передайте `{}`.

### service_info

**HTTP** · Версия HTTP-сервиса и доступные права текущего подключения

В одиночном подключении передайте `{}`.

### index_status

**XML / EDT** · Состав индекса, время с обходом каталогов, повторное использование XML и BSL, состояние графа вызовов (graph_loaded), ошибки

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### index_refresh

**XML / EDT** · Запустить обновление индекса в фоне или проверить статус

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`mode`** | `string` | start запускает проверку файлов, status возвращает состояние. · `start`, `status` |

### reload_dump

**XML / EDT** · Обновить индекс после изменения XML и состава файлов BSL

В одиночном подключении передайте `{}`.

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="metadata"></a>

## Метаданные и связи

Как устроен документ и что затронет изменение реквизита?

[`get_configuration_info`](#get_configuration_info) · [`get_metadata_tree`](#get_metadata_tree) · [`find_object`](#find_object) · [`get_object_structure`](#get_object_structure) · [`metadata_summary`](#metadata_summary) · [`object_dossier`](#object_dossier) · [`object_markdown`](#object_markdown) · [`analyze_subsystems`](#analyze_subsystems) · [`find_event_subscriptions`](#find_event_subscriptions) · [`find_references`](#find_references) · [`find_data_path`](#find_data_path) · [`impact_analysis`](#impact_analysis) · [`role_rights`](#role_rights)

### get_configuration_info

**XML / EDT или HTTP** · Сведения о конфигурации 1С

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Только с выгрузкой. Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |

### get_metadata_tree

**XML / EDT или HTTP** · Число объектов по видам или список по точному ключу filter

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Только с выгрузкой. Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `filter` | `string` | Ключ категории метаданных. |

### find_object

**XML / EDT** · Метаданные и модули по имени, синониму, полному имени или GUID

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Имя, полное имя, синоним или GUID. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### get_object_structure

**XML / EDT или HTTP** · Структура объекта 1С. Например Catalog или Document

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| `extension` | `string` | Только с выгрузкой. Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `section` | `string` | Раздел для постраничного чтения, например elements, attributes, commands, events, parameters, dynamic_lists, fields, tabularParts, properties |
| `subsystem_content_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 500 |
| `subsystem_content_offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### metadata_summary

**XML / EDT** · Сводка XML. Укажите kind (configuration, object, subsystem), object_type и name

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `common_content_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 500 |
| `common_content_offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `exchange_content_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 500 |
| `exchange_content_offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `extension` | `string` | Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `kind` | `string` | По умолчанию configuration. Для object нужны object_type и name, для subsystem — name. · `configuration`, `object`, `subsystem` |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `name` | `string` | Имя без префикса вида, не синоним. |
| `object_type` | `string` | Технический вид объекта, например Catalog или Document. |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `predefined_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 500 |
| `predefined_offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `section` | `string` | Раздел для постраничного чтения, например elements, attributes, commands, events, parameters, dynamic_lists, fields, tabularParts, properties |
| `subsystem_content_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 500 |
| `subsystem_content_offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### object_dossier

**XML / EDT** · Связи, регистры движений и СКД отчёта. Укажите полное имя или GUID

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Полное имя объекта метаданных, например Document.Заказ. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `section` | `string` | Раздел для постраничного чтения, например elements, attributes, commands, events, parameters, dynamic_lists, fields, tabularParts, properties |

### object_markdown

**XML / EDT** · Документация Markdown по полному имени или GUID

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Полное имя объекта метаданных, например Document.Заказ. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### analyze_subsystems

**XML / EDT или HTTP** · Состав подсистем. action: containing, intersections или orphans

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`action`** | `string` | containing для object, intersections для пересечений, orphans для объектов вне подсистем. · `containing`, `intersections`, `orphans` |
| `cross_branch_only` | `boolean` | Учитывать только пересечения разных верхних ветвей. |
| `details` | `boolean` | Включить дополнительные сведения в ответ. |
| `extension` | `string` | Только с выгрузкой. Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `object` | `string` | Полное имя, например Catalog.Товары. |
| `object_type` | `string` | Технический вид объекта, например Catalog или Document. |
| `scope` | `string` | Источник данных. auto выбирает автоматически, base читает выгрузку, live обращается к базе. · `auto`, `base`, `live` |

### find_event_subscriptions

**XML / EDT** · Подписки XML на объект и его менеджер, включая определяемые типы и все объекты вида

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`name`** | `string` | Имя без префикса вида, не синоним. |
| `extension` | `string` | Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `object_type` | `string` | Технический вид объекта, например Catalog или Document. |

### find_references

**XML / EDT** · Ссылки на идентификатор в XML и BSL

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Имя или полное имя для буквального поиска по границам слов в XML и BSL. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### find_data_path

**XML / EDT** · Цепочка ссылок XML по полным именам объектов

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`from`** | `string` | Полное имя объекта метаданных. |
| **`to`** | `string` | Полное имя объекта метаданных. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### impact_analysis

**XML / EDT** · Зависимости объекта и кандидаты в коде, формах и правах

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Полное имя объекта метаданных, например Document.Заказ. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `field` | `string` | Имя поля или свойства без префикса. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### role_rights

**XML / EDT** · Явные права и RLS. role — имя роли, query — полное имя объекта. Без query также шаблоны и настройки

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `query` | `string` | Полное имя объекта метаданных, например Document.Заказ. |
| `role` | `string` | Имя роли. Без фильтра возвращаются все роли. |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="code"></a>

## Поиск по BSL и граф вызовов

Где объявлена процедура и откуда её вызывают?

[`search_code`](#search_code) · [`read_module`](#read_module) · [`go_to_definition`](#go_to_definition) · [`get_method_structure`](#get_method_structure) · [`method_calls`](#method_calls) · [`find_call_path`](#find_call_path) · [`find_usages`](#find_usages) · [`infer_type`](#infer_type) · [`rename_preview`](#rename_preview) · [`extract_queries`](#extract_queries)

### search_code

**XML / EDT** · Поиск BSL (exact, regex, fts, smart, all_of). Результаты в rows. При has_more передайте next_offset как offset

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `category` | `string` | Вид объекта, например Catalog или Справочник. |
| `extension` | `string` | Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `mode` | `string` | По умолчанию smart. exact ищет текст, regex — регулярное выражение, fts требует SQLite, all_of ищет все terms. · `smart`, `all_of`, `exact`, `regex`, `fts` |
| `module` | `string` | Имя файла без .bsl или русский вид, например ObjectModule или МодульОбъекта. |
| `namespace` | `string` | base для основной конфигурации, ext для расширений. Без фильтра обе области. · `base`, `ext` |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Файл BSL или папка относительно выгрузки, с конечным / или без него. Только exact, regex и fts. |
| `query` | `string` | Текст поиска или выражение regex. Для all_of вместо query задайте terms. |
| `terms` | `array` | Только all_of. От 2 до 16 разных строк без query. · Элементы `string` · Минимум элементов 2 · Максимум элементов 16 |

### read_module

**XML / EDT** · Чтение BSL по path из поиска или modules. Для расширения укажите extension, offset с нуля

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### go_to_definition

**XML / EDT** · Объявления процедур и функций по снимку. stale=true при изменении файла. Для новых методов обновите индекс или задайте path

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Имя процедуры или функции без модуля и скобок. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Путь BSL для чтения текущего файла. Без path поиск по снимку, после правок нужен index_refresh. |

### get_method_structure

**XML / EDT** · Блоки, вызовы и строки метода

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| **`query`** | `string` | Имя процедуры или функции без модуля и скобок. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### method_calls

**XML / EDT** · Объявления, входящие, исходящие вызовы и перехваты по имени Метод или Модуль.Метод

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Метод или Модуль.Метод. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Относительный путь модуля BSL от корня выгрузки через /. |

### find_call_path

**XML / EDT** · Цепочка статических вызовов между методами Модуль.Метод

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`from`** | `string` | Метод в формате Модуль.Метод. |
| **`to`** | `string` | Метод в формате Модуль.Метод. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### find_usages

**XML / EDT** · Упоминания идентификатора без строк и комментариев

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Один идентификатор BSL без квалификатора и регулярных выражений. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Относительный путь модуля BSL от корня выгрузки через /. |

### infer_type

**XML / EDT** · Последнее явное присваивание до строки в методе

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`line`** | `integer` | Номер строки начиная с 1. · Минимум 1 |
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| **`query`** | `string` | Имя переменной. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### rename_preview

**XML / EDT** · Кандидаты переименования без записи

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| **`query`** | `string` | Один идентификатор BSL без квалификатора и регулярных выражений. |
| **`replacement`** | `string` | Новое значение для замены. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### extract_queries

**XML / EDT** · Строковые запросы модуля, фильтр по таблице или полю

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Ключ расширения из list_extensions. |
| `field` | `string` | Имя поля или свойства без префикса. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `table` | `string` | Полное имя таблицы на русском или английском. Имя регистра включает его виртуальные таблицы. |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="review"></a>

## Качество кода и Git

Что изменилось и где возможны ошибки или лишние обращения к базе?

[`check_bsl`](#check_bsl) · [`analyze_bsl`](#analyze_bsl) · [`analyze_flow`](#analyze_flow) · [`code_metrics`](#code_metrics) · [`find_calls_in_loop`](#find_calls_in_loop) · [`find_dead_code`](#find_dead_code) · [`git_history`](#git_history) · [`git_blame`](#git_blame) · [`review_changes`](#review_changes) · [`compare_modules`](#compare_modules)

### check_bsl

**Без базы** · Статические предупреждения BSL, context client или server

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`code`** | `string` | Исходный код BSL. |
| `context` | `string` | Контекст BSL, client или server. |

### analyze_bsl

**XML / EDT** · Диагностика модуля и потенциально дорогие операции

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### analyze_flow

**XML / EDT** · Переходы, выходы, кандидаты недостижимого кода и пустые исключения

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| **`query`** | `string` | Имя процедуры или функции без модуля и скобок. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### code_metrics

**XML / EDT** · Размер, ветвления и вложенность методов

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### find_calls_in_loop

**XML / EDT** · Вызовы внутри циклов модуля

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### find_dead_code

**XML / EDT** · Методы без явных входящих вызовов, кандидаты для проверки

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### git_history

**XML / EDT** · История индексированного модуля

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### git_blame

**XML / EDT** · Авторство строк модуля

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### review_changes

**XML / EDT** · Изменённые строки модуля относительно HEAD

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### compare_modules

**XML / EDT** · Построчное сравнение модулей

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`other`** | `string` | Путь второго модуля BSL. |
| **`path`** | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="generation"></a>

## Справка и генерация BSL

Как проверить сигнатуру или подготовить заготовку метода?

[`bsl_syntax_help`](#bsl_syntax_help) · [`platform_help`](#platform_help) · [`generate_bsl`](#generate_bsl) · [`async_convert`](#async_convert) · [`generate_print_form`](#generate_print_form)

### bsl_syntax_help

**Без базы** · Справка BSL по русскому или английскому названию, синтаксис, параметры и пример

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Искомое имя или текст. |

### platform_help

**Без базы при наличии локального `shcntx_ru.hbk`** · Поиск типов, методов и свойств в локальном shcntx_ru.hbk

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Искомое имя или текст. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### generate_bsl

**Без базы** · Шаблон BSL. mode procedure, function или query. name — идентификатор, fields — имена параметров, для query нужен query

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`mode`** | `string` | Режим выполнения операции. · `procedure`, `function`, `query` |
| **`name`** | `string` | Имя без префикса вида, не синоним. |
| `fields` | `array` | Список имён полей или параметров. · Элементы `string` |
| `query` | `string` | Текст запроса 1С. |

### async_convert

**Без базы** · Предпросмотр перевода одного метода BSL на Асинх и Ждать для Вопрос и Предупреждение

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`code`** | `string` | Исходный код BSL. |

### generate_print_form

**Без базы** · Каркас BSL для макета с областями Шапка и Строка. name — имя макета, fields — параметры строки

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`fields`** | `array` | Список имён полей или параметров. · Элементы `string` |
| **`name`** | `string` | Имя без префикса вида, не синоним. |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="forms"></a>

## Формы и XML

Как связаны элементы формы, команды и обработчики?

[`get_form_structure`](#get_form_structure) · [`get_form_handlers`](#get_form_handlers) · [`form_patterns`](#form_patterns) · [`managed_form_edit`](#managed_form_edit) · [`ordinary_form_info`](#ordinary_form_info) · [`ordinary_form_edit`](#ordinary_form_edit) · [`xml_validate`](#xml_validate) · [`xml_patch`](#xml_patch)

### get_form_structure

**XML / EDT или HTTP** · Структура формы 1С. Имя формы доступно для XML

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| `extension` | `string` | Только с выгрузкой. Ключ из list_extensions. Без ключа поиск охватывает все модули, метаданные относятся к основной конфигурации. |
| `form_name` | `string` | Имя формы объекта. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `section` | `string` | Раздел для постраничного чтения, например elements, attributes, commands, events, parameters, dynamic_lists, fields, tabularParts, properties |

### get_form_handlers

**XML / EDT** · Обработчики событий и команды по пути к Form.xml

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`path`** | `string` | Относительный путь к Form.xml. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### form_patterns

**Без базы** · Компоновка форм: document, catalog, list, processing, wizard, all

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `selection` | `string` | Шаблон формы, например document или all. · `document`, `catalog`, `list`, `processing`, `wizard`, `all` |

### managed_form_edit

**Без базы** · Предпросмотр Form.xml. name элемента, field простого свойства, mode set/add/remove, expected и replacement

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Исходный XML в виде строки. |
| **`field`** | `string` | Имя поля или свойства без префикса. |
| **`mode`** | `string` | Режим выполнения операции. · `set`, `add`, `remove` |
| **`name`** | `string` | Имя без префикса вида, не синоним. |
| `element` | `string` | Вид добавляемого элемента формы. |
| `expected` | `string` | Ожидаемое исходное значение. |
| `replacement` | `string` | Новое значение для замены. |

### ordinary_form_info

**Без базы** · Структура Form.bin в base64. Предпросмотр текстовых записей form и module

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Содержимое Form.bin в base64. |

### ordinary_form_edit

**Без базы** · Замена одной уникальной строки в кавычках записи form без изменения размера UTF-8. Возвращает base64

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Содержимое Form.bin в base64. |
| **`expected`** | `string` | Ожидаемое исходное значение. |
| **`replacement`** | `string` | Новое значение для замены. |

### xml_validate

**Без базы** · Статическая проверка XML 1С в памяти. kind: form, skd, role, cfe, meta

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Исходный XML в виде строки. |
| **`kind`** | `string` | Вид проверяемого XML. · `form`, `role`, `skd`, `meta`, `cfe` |

### xml_patch

**Без базы** · Заменить текст одного листового элемента по полному пути локальных имён через / и точному expected. Возвращает XML без записи

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Исходный XML в виде строки. |
| **`expected`** | `string` | Ожидаемое исходное значение. |
| **`kind`** | `string` | Вид проверяемого XML. · `form`, `role`, `skd`, `meta`, `cfe` |
| **`path`** | `string` | Полный путь XML от корневого элемента. |
| **`replacement`** | `string` | Новое значение для замены. |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="extensions"></a>

## Расширения и версии

Что изменилось после обновления и какие расширения установлены?

[`list_extensions`](#list_extensions) · [`extension_inventory`](#extension_inventory) · [`live_extensions`](#live_extensions) · [`compare_extensions`](#compare_extensions) · [`compare_metadata`](#compare_metadata) · [`compare_configurations`](#compare_configurations)

### list_extensions

**XML / EDT** · Вложенные расширения XML с однозначными ключами, именами и путями

В одиночном подключении передайте `{}`.

### extension_inventory

**HTTP** · Список установленных расширений и версий без передачи кода

В одиночном подключении передайте `{}`.

### live_extensions

**HTTP** · Установленные CFE и их модули из HTTP. Для поиска укажите query, для чтения — extension_module из списка.

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `extension` | `string` | Ключ расширения из list_extensions. |
| `extension_module` | `string` | — |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `query` | `string` | Искомое имя или текст. |

### compare_extensions

**XML / EDT** · Сравнение расширения с основой или вторым расширением

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`extension`** | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `other` | `string` | Ключ второго расширения. Без него сравнение с основной конфигурацией. |

### compare_metadata

**XML / EDT** · Различия двух объектов по именам

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`other`** | `string` | Полное имя второго объекта. |
| **`query`** | `string` | Полное имя объекта метаданных, например Document.Заказ. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### compare_configurations

**`--bases` с двумя выгрузками** · Сравнить две выгрузки. query добавляет анализ влияния объекта в каждой версии

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`base`** | `string` | Подключение 1С · Имя из `enum` поля `base` |
| **`other`** | `string` | Ключ второй базы с выгрузкой. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `query` | `string` | Полное имя объекта метаданных, например Document.Заказ. · Минимальная длина 1 |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="queries"></a>

## Запросы и производительность

Как проверить запрос до выполнения и сравнить результаты?

[`analyze_query`](#analyze_query) · [`optimize_query`](#optimize_query) · [`validate_query_offline`](#validate_query_offline) · [`validate_query`](#validate_query) · [`execute_query`](#execute_query) · [`query_package`](#query_package) · [`compare_query_results`](#compare_query_results) · [`benchmark_query`](#benchmark_query)

### analyze_query

**Без базы** · Таблицы, поля, параметры и предупреждения запроса

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |

### optimize_query

**Без базы** · Диагностика запроса без исполнения, строки и рекомендации. context=loop для вызова в цикле

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |
| `context` | `string` | Укажите loop для вызова внутри цикла. |

### validate_query_offline

**XML / EDT** · Локальная сверка запроса с метаданными, без выполнения

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |
| `extension` | `string` | Ключ расширения из list_extensions. |

### validate_query

**HTTP** · Проверить синтаксис без выполнения

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |

### execute_query

**HTTP** · Чтение 1С. Один запрос ВЫБРАТЬ или SELECT

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |
| `include_references` | `boolean` | — |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `parameters` | `object` | — |

### query_package

**HTTP** · query_package/1: возрастающие индексы операторов с нуля, parameters — объект типизированных значений. protocol=legacy только для локального CFE 0.10.0

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |
| `parameters` | `object` | — |
| `protocol` | `string` | — |
| `result_indices` | `array` | Элементы `integer` |
| `row_limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `timeout` | `integer` | Минимум 1 · Максимум 120 |

### compare_query_results

**HTTP** · Сравнить две упорядоченные выборки в пределах limit

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`other`** | `string` | Текст второго запроса 1С. |
| **`query`** | `string` | Текст запроса 1С. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `parameters` | `object` | — |

### benchmark_query

**HTTP** · Время одного чтения с учётом HTTP

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`query`** | `string` | Текст запроса 1С. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `parameters` | `object` | — |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="records"></a>

## Чтение данных и журналы

Как сопоставить документы и найти событие в журнале?

[`get_storage_structure`](#get_storage_structure) · [`count_records`](#count_records) · [`read_record`](#read_record) · [`compare_records`](#compare_records) · [`get_event_log`](#get_event_log) · [`analyze_log`](#analyze_log) · [`job_diagnose`](#job_diagnose)

### get_storage_structure

**HTTP** · Таблицы и индексы объекта 1С

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |

### count_records

**HTTP** · Число записей Catalog или Document с фильтрами

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| `organization` | `object` | — |
| `period` | `object` | — |

### read_record

**HTTP** · Прочитать элемент справочника или документ по UUID. fields — имена реквизитов и табличных частей. version нужна для изменений.

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| **`uuid`** | `string` | — |
| `fields` | `array` | Список имён полей или параметров. · Элементы `string` |

### compare_records

**HTTP** · Сравнить два объекта одного типа по выбранным реквизитам

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`fields`** | `array` | Список имён полей или параметров. · Элементы `string` |
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| **`other_uuid`** | `string` | — |
| **`uuid`** | `string` | — |

### get_event_log

**HTTP** · Журнал регистрации 1С

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `end_date` | `string` | — |
| `event` | `array` | Элементы `string` |
| `level` | `string` | — |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `start_date` | `string` | — |
| `user` | `string` | — |

### analyze_log

**Без базы** · Сводка фрагмента технологического журнала по событиям, длительности и блокировкам

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | Фрагмент технологического журнала. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |

### job_diagnose

**HTTP** · Диагностика JOB-DIAG-1, job_kind background или scheduled, местное время ГГГГ-ММ-ДДTчч:мм:сс

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`end_date`** | `string` | — |
| **`job_id`** | `string` | — |
| **`job_kind`** | `string` | `scheduled`, `background` |
| **`start_date`** | `string` | — |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="write"></a>

## Изменение данных

Какие операции с записями можно разрешить через HTTP?

[`create_record`](#create_record) · [`update_record`](#update_record) · [`delete_record`](#delete_record)

### create_record

**HTTP с `--access full`** · Создать элемент справочника или непроведённый документ. values — объект реквизитов (строка, число, булево или {type:date|reference|enum,value:...}), sections — объект массивов строк табличных частей. Только по явному поручению пользователя, confirm=true.

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`confirm`** | `boolean` | — |
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| **`values`** | `object` | — |
| `sections` | `object` | — |

### update_record

**HTTP с `--access full`** · Изменить перечисленные реквизиты объекта с версией из read_record. sections заменяет только переданные табличные части целиком. Требуется confirm=true.

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`confirm`** | `boolean` | — |
| **`expected_version`** | `string` | — |
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| **`uuid`** | `string` | — |
| **`values`** | `object` | — |
| `sections` | `object` | — |

### delete_record

**HTTP с `--access full`** · Пометить объект на удаление. Объект останется в базе. Физическое удаление недоступно. Только по явному поручению, confirm=true.

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`confirm`** | `boolean` | — |
| **`expected_version`** | `string` | — |
| **`object_name`** | `string` | Имя без префикса вида, не синоним. |
| **`object_type`** | `string` | Технический вид объекта, например Catalog или Document. |
| **`uuid`** | `string` | — |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="jobs"></a>

## Исполнение BSL и задания

Какие команды доступны в изолированном контуре исполнения?

[`execute_bsl`](#execute_bsl) · [`list_background_jobs`](#list_background_jobs) · [`get_background_job`](#get_background_job) · [`list_scheduled_jobs`](#list_scheduled_jobs) · [`job_history`](#job_history) · [`job_run`](#job_run) · [`job_cancel`](#job_cancel)

### execute_bsl

**HTTP с `--access execute`** · Выполнить произвольный BSL в 1С. Возможна запись. Только по прямому поручению. mode full или eval. Таймаут не отменяет операцию

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`code`** | `string` | Исходный код BSL. |
| **`confirm`** | `boolean` | — |
| **`mode`** | `string` | Режим выполнения операции. · `full`, `eval` |
| `timeout` | `integer` | Минимум 1 · Максимум 120 |

### list_background_jobs

**HTTP с `--access execute`** · Доступные фоновые задания в контексте 1С

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |

### get_background_job

**HTTP с `--access execute`** · Найти фоновое задание по UUID

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`job_id`** | `string` | — |

### list_scheduled_jobs

**HTTP с `--access execute`** · Регламентные задания в контексте 1С

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |

### job_history

**HTTP с `--access execute`** · История фоновых запусков регламентного задания по UUID

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`job_id`** | `string` | — |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |

### job_run

**HTTP с `--access execute`** · Запросить ручной запуск включённого регламентного задания по UUID через БСП. Требуется явное подтверждение

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`confirm`** | `boolean` | — |
| **`job_id`** | `string` | — |

### job_cancel

**HTTP с `--access execute`** · Запросить отмену активного фонового задания по UUID. Требуется явное подтверждение

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`confirm`** | `boolean` | — |
| **`job_id`** | `string` | — |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="batch"></a>

## Пакетный анализ и тесты

Как проверить несколько гипотез и прочитать готовые отчёты?

[`workflow_check`](#workflow_check) · [`analysis_start`](#analysis_start) · [`analysis_batch`](#analysis_batch) · [`analysis_result`](#analysis_result) · [`analysis_end`](#analysis_end) · [`diagnostic_report`](#diagnostic_report) · [`test_report`](#test_report)

### workflow_check

**XML / EDT** · Сводка XML без записи. debug (path и query метода), performance (path), impact (query объекта), testing (JUnit, details=true для SARIF). content — фрагмент техжурнала

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`mode`** | `string` | Режим выполнения операции. · `debug`, `performance`, `impact`, `testing` |
| `content` | `string` | Фрагмент технологического журнала. |
| `details` | `boolean` | Включить дополнительные сведения в ответ. |
| `extension` | `string` | Ключ расширения из list_extensions. |
| `field` | `string` | Имя поля или свойства без префикса. |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `path` | `string` | Относительный путь модуля BSL от корня выгрузки через /. |
| `query` | `string` | Имя метода для debug или объект для impact. |

### analysis_start

**XML / EDT** · Открыть временную сессию чтения

В одиночном подключении передайте `{}`.

### analysis_batch

**XML / EDT** · Выполнить локальные операции в сессии

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`session`** | `string` | Идентификатор из analysis_start. |
| **`steps`** | `array` | От 1 до 16 локальных шагов с name и arguments. · Элементы `object` · Минимум элементов 1 · Максимум элементов 16 |

### analysis_result

**XML / EDT** · Страница результатов сессии

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`session`** | `string` | Идентификатор из analysis_start. |
| `detail` | `string` | brief для краткого результата. |
| `fields` | `array` | Список имён полей или параметров. · Элементы `string` |
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `max_chars` | `integer` | Максимальная длина результата в символах. · Минимум 128 · Максимум 4194304 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

### analysis_end

**XML / EDT** · Удалить результаты сессии

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`session`** | `string` | Идентификатор из analysis_start. |

### diagnostic_report

**`--dump` и файл отчёта `--sarif`** · Результаты bsl-analyzer из файла SARIF, выбранного оператором

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |
| `path` | `string` | Фильтр по пути файла в SARIF. |
| `rule` | `string` | Идентификатор правила SARIF. |

### test_report

**`--dump` и файл отчёта `--junit`** · Итоги YAxUnit из файла JUnit, выбранного оператором

| Параметр | Тип | Значения и назначение |
|---|---|---|
| `limit` | `integer` | Максимум элементов на странице. · Минимум 1 · Максимум 1000 |
| `mode` | `string` | По умолчанию все тесты. failed оставляет только ошибки. · `all`, `failed` |
| `offset` | `integer` | Сколько первых элементов пропустить, по умолчанию 0. · Минимум 0 |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="project"></a>

## Внешние обработки и файлы проекта

Как подготовить EPF, ERF, справку, схему или сетку изображения?

[`external_init`](#external_init) · [`external_read`](#external_read) · [`external_edit`](#external_edit) · [`help_add`](#help_add) · [`register_schema`](#register_schema) · [`image_grid`](#image_grid)

### external_init

**`--project-root` и функция сборки `project`** · Новый проект epf или erf, для отчёта возможен schema_path к СКД

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`kind`** | `string` | — |
| **`name`** | `string` | — |
| **`output`** | `string` | — |
| `schema_path` | `string` | — |

### external_read

**`--project-root` и функция сборки `project`** · Чтение XML или BSL проекта с SHA-256

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`directory`** | `string` | — |
| **`path`** | `string` | — |

### external_edit

**`--project-root` и функция сборки `project`** · Сохранить правку XML или BSL в отдельной копии проекта

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | — |
| **`directory`** | `string` | — |
| **`expected_sha256`** | `string` | — |
| **`output`** | `string` | — |
| **`path`** | `string` | — |

### help_add

**`--project-root` и функция сборки `project`** · Создать русскую справку внешней обработки или отчёта. Только patch

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`content`** | `string` | — |
| **`expected_source_sha256`** | `string` | — |
| **`language`** | `string` | — |
| **`manifest_path`** | `string` | — |
| **`mode`** | `string` | — |

### register_schema

**`--project-root` и функция сборки `project`** · Создать новый JSON-манифест локальной XSD

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`manifest_path`** | `string` | — |
| **`version`** | `string` | — |
| **`xsd_path`** | `string` | — |
| `expected_sha256` | `string` | — |
| `source_url` | `string` | — |

### image_grid

**`--project-root` и функция сборки `project`** · Создать новый PNG с сеткой и нумерацией по PNG/JPEG

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`input_path`** | `string` | — |
| **`output_path`** | `string` | — |
| **`spacing`** | `integer` | Минимум 16 · Максимум 8192 |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)

<a name="notes"></a>

## Заметки и шаблоны

Как сохранить договорённости по базе и общие примеры?

[`memory_search`](#memory_search) · [`memory_add`](#memory_add) · [`memory_remove`](#memory_remove)

### memory_search

**`--memory-dir` и ключ заметок** · Чтение карточек. scope notes для базы, templates для всех баз

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`scope`** | `string` | `notes`, `templates` |
| `id` | `string` | — |
| `limit` | `integer` | Минимум 1 · Максимум 1000 |
| `offset` | `integer` | Минимум 0 |
| `query` | `string` | — |

### memory_add

**`--memory-dir` и ключ заметок с `--memory-write`** · Новая карточка. Для templates укажите kind bsl или query

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`scope`** | `string` | `notes`, `templates` |
| **`text`** | `string` | — |
| **`title`** | `string` | — |
| `kind` | `string` | — |
| `tags` | `array` | Элементы `string` |

### memory_remove

**`--memory-dir` и ключ заметок с `--memory-write`** · Удаление по UUID в указанной области

| Параметр | Тип | Значения и назначение |
|---|---|---|
| **`id`** | `string` | — |
| **`scope`** | `string` | `notes`, `templates` |

[К разделам справочника](#catalog) · [К задачам в README](../README.md#каталог-инструментов)
