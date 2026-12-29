---
name: mcp-1c-metadata
description: Найти реквизиты, табличные части, подсистемы и связи объекта 1С перед разработкой через mcp-1c-rust.
---

Уточни тип и полное имя через `find_object`, при совпадении синонимов сравни GUID. Для HTTP используй `get_metadata_tree` и `get_object_structure` с object_type и object_name. Прочитай нужный section с offset и limit. Различай реквизиты шапки и строки.

Для принадлежности подсистеме вызови `analyze_subsystems` с action=containing. Проверь направление ссылок через `find_data_path`, регистры через `object_dossier`. Перед добавлением поля проверь `impact_analysis` и права. При наличии пакета PowerShell правь копию через meta-edit и проверь meta-validate. Сравни имена, типы и UUID до и после.

Для изменения текстового значения в памяти используй `xml_patch` с kind=meta, content, полным path от корня, expected и replacement. Сверь valid и diff до сохранения. Для добавления узлов нужен профильный редактор.
