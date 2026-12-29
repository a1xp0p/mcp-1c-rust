# Сторонние материалы и проекты

Собственные материалы mcp-1c-rust распространяются по [лицензии MIT](LICENSE). Ниже отдельно указаны заимствованные материалы, внешние программы и проекты, изученные при разработке.

## Дополнительный пакет PowerShell

[cc-1c-skills](https://github.com/Nikolay-Shirokov/cc-1c-skills/tree/081855f072c3d297df4cd2a894abf316997f1a01) · Copyright (c) 2025-2026 Nick Shirokov · MIT. В проекте изучены подходы к проверке и редактированию объектов 1С. Скрипт Install-1CXmlTools.ps1 отдельно получает материалы этой ревизии и сохраняет их исходную лицензию в LICENSE каталога пакета. При распространении пакета сохраняйте её полностью.

## Справочник BSL и расширение 1С

Из проекта [feenlace/mcp-1c, ревизия 8509ee4](https://github.com/feenlace/mcp-1c/tree/8509ee4) адаптированы данные [bsl/functions.go](https://github.com/feenlace/mcp-1c/blob/8509ee4/bsl/functions.go). В mcp-1c-rust справочник хранится в `src/bsl.json` и встроен в исполняемый файл. При распространении сохраняйте следующее уведомление и полный текст лицензии исходного проекта.

Отдельно распространяемое расширение MCP_HTTPService.cfe также основано на этой ревизии с изменениями обработчика пакетных запросов. В выпуске 2.8.1 основой служит публичный MCP_HTTPService.cfe из релиза 1.0.0. Добавлены роль MCP_Исполнение, обработчики исполнения и диагностики заданий. Расширение поставляется отдельно и внутри Windows-архива 2.8.1.

### Исходное уведомление feenlace/mcp-1c

```text
MIT License

Copyright (c) 2026 ИП Манкевич Анастасия Александровна

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Внешние инструменты и источники идей

При проектировании версии 2.0 мы изучили пять проектов. Ссылки на лицензии относятся к рассмотренным ревизиям. Перечисленные программы в комплект mcp-1c-rust не входят.

| Проект | Что изучали | Лицензия проекта |
|---|---|---|
| [Regsorm/code-index-mcp](https://github.com/Regsorm/code-index-mcp) | Индекс SQLite, поиск по коду и графы связей | [MIT](https://github.com/Regsorm/code-index-mcp/blob/01ceada/LICENSE) |
| [itrous/bsl-analyzer](https://github.com/itrous/bsl-analyzer) | Семантический анализ BSL и диагностика. Скрипт Invoke-Analysis.ps1 запускает установленный отдельно анализатор, сервер читает его отчёты SARIF | [MIT](https://github.com/itrous/bsl-analyzer/blob/b28ecb0/LICENSE-MIT) и [NOTICE](https://github.com/itrous/bsl-analyzer/blob/b28ecb0/NOTICE) |
| [DitriXNew/EDT-MCP](https://github.com/DitriXNew/EDT-MCP) | Сценарии разработки, тестирования и диагностики в 1С:EDT | [GNU AGPL v3](https://github.com/DitriXNew/EDT-MCP/blob/3a8ea33/LICENSE) |
| [Dach-Coin/rlm-tools-bsl](https://github.com/Dach-Coin/rlm-tools-bsl) | Сеансы анализа, пакетные операции и компактные ответы | [MIT](https://github.com/Dach-Coin/rlm-tools-bsl/blob/baf06e7/LICENSE) |
| [IngvarConsulting/unica](https://github.com/IngvarConsulting/unica) | Совместная поставка навыков и MCP-сервера, проверка и сравнение изменений | [GNU LGPL v3](https://github.com/IngvarConsulting/unica/blob/2b0b777/LICENSE) |

Скрипт Invoke-YAxUnit.ps1 рассчитан на тестовую базу с отдельно установленным [YAxUnit](https://github.com/bia-technologies/yaxunit). Сервер читает результаты тестов в формате JUnit.

## Зависимости сборки

Перечень зависимостей Rust и зафиксированные версии приведены в [Cargo.toml](https://github.com/a1xp0p/mcp-1c-rust/blob/v2.0.1/Cargo.toml) и [Cargo.lock](https://github.com/a1xp0p/mcp-1c-rust/blob/v2.0.1/Cargo.lock). Для библиотек действуют лицензии соответствующих правообладателей.
