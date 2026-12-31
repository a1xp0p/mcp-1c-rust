---
name: mcp-1c-metadata
description: Найти реквизиты, табличные части, подсистемы и связи объекта 1С перед разработкой через mcp-1c-rust.
---

Уточни тип и полное имя через `find_object`, при совпадении синонимов сравни GUID. Для HTTP используй `get_metadata_tree` и `get_object_structure` с object_type и object_name. Прочитай нужный section с offset и limit. Различай реквизиты шапки и строки.

Для XML запрашивай у `metadata_summary` с kind=object раздел attributes для шапки, tabularParts для табличных частей с колонками или values для перечисления. С --index-dir эти разделы сохраняются в SQLite при первом чтении объекта. Проверь total и дочитай страницы. После изменений обнови индекс через `index_refresh`.

Для принадлежности подсистеме вызови `analyze_subsystems` с action=containing. Проверь направление ссылок через `find_data_path`, регистры через `object_dossier`. Перед добавлением поля проверь `impact_analysis` и права. При наличии пакета PowerShell правь копию через meta-edit и проверь meta-validate. Сравни имена, типы и UUID до и после.

Для изменения текстового значения в памяти используй `xml_patch` с kind=meta, content, полным path от корня, expected и replacement. Сверь valid и diff до сохранения. Для добавления узлов нужен профильный редактор.

Для константы и определяемого типа проверь types, для документа based_on, для веб-сервиса `operations[].procedure`, для HTTP-сервиса url_templates. У containing указывай полное имя в object. Для `find_event_subscriptions` передавай имя без вида в name и при необходимости вид в object_type. Если объект не найден, проверь имя и расширение.
