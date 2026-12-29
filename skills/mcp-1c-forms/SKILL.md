---
name: mcp-1c-forms
description: Исследовать или изменить управляемую форму 1С, привязки данных, обработчики и команды через mcp-1c-rust.
---

Найди владельца и форму через `find_object`, получи `get_form_structure` по разделам elements, attributes, events и commands. Сопоставь DataPath с реквизитом формы и полем объекта. Через `get_form_handlers` по пути Form.xml проверь связь события с методом, открой модуль через `read_module`.

Для новой формы подбери компоновку через `form_patterns`. В копии используй form-compile или form-edit из дополнительного пакета. Проверь XML через `xml_validate` с kind=form, затем form-validate. Проверь доступность элементов под нужной ролью и открытие формы в тестовом клиенте, если он доступен.

Для одного простого свойства используй `managed_form_edit` с name, element, field и expected. Сравни результат с исходником, проверь копию через scripts/Test-Configuration.ps1. Для обычной формы передавай Form.bin как base64 в `ordinary_form_info`. Инструмент `ordinary_form_edit` меняет единственную строку в кавычках на строку той же длины UTF-8. Не изменяй исходник до проверки копии.
