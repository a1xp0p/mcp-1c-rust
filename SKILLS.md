# Навыки mcp-1c-rust 2.9.0

В EXE встроены 16 руководств из каталога skills. Подключение к базе настраивается [отдельно](README.md). При старте сервер возвращает основную инструкцию в initialize.instructions. Клиент может выбрать руководство по resources/list и получить его через resources/read. У одноимённых шаблонов prompts/get один обязательный строковый аргумент task. Все руководства доступны и без базы. Доступность команд зависит от tools/list.

## Установка

В PowerShell 7.2+ из корня проекта выберите подходящую команду. Ключ -WhatIf показывает будущие пути. Существующие каталоги навыков и готовый Markdown сохраняются. Для сравнения версий используйте новую папку через -Destination.

```powershell
./scripts/Install-Skills.ps1 -Client Codex
./scripts/Install-Skills.ps1 -Client Claude
./scripts/Install-Skills.ps1 -Client Agents -Destination ./example/.agents/skills
./scripts/Install-Skills.ps1 -Client Markdown -Destination ./guides
```

Codex использует каталог skills под CODEX_HOME или ~/.codex, Claude — ~/.claude/skills. Для DeepSeek, Kimi, Qwen и других моделей в клиентах без поддержки навыков приложите guides/mcp-1c.md как контекст проекта. Если клиент предоставляет MCP resources, можно читать по одному руководству. Сам файл Markdown не подключает инструменты.

## Как выбрать сценарий

| Навык | Когда применять |
|---|---|
| [mcp-1c](skills/mcp-1c/SKILL.md) | Выбрать базу, XML или HTTP |
| [mcp-1c-metadata](skills/mcp-1c-metadata/SKILL.md) | Изучить объект и подсистемы |
| [mcp-1c-analysis](skills/mcp-1c-analysis/SKILL.md) | Проследить ссылки и влияние изменения |
| [mcp-1c-bsl](skills/mcp-1c-bsl/SKILL.md) | Проверить контекст и сигнатуры BSL |
| [mcp-1c-query](skills/mcp-1c-query/SKILL.md) | Проверить запрос и сравнить результаты |
| [mcp-1c-forms](skills/mcp-1c-forms/SKILL.md) | Разобрать команды и привязки формы |
| [mcp-1c-skd](skills/mcp-1c-skd/SKILL.md) | Проверить наборы и итоги отчёта |
| [mcp-1c-extensions](skills/mcp-1c-extensions/SKILL.md) | Проверить заимствования и перехваты |
| [mcp-1c-rights](skills/mcp-1c-rights/SKILL.md) | Сравнить права и ограничения RLS |
| [mcp-1c-data](skills/mcp-1c-data/SKILL.md) | Сопоставить или изменить запись |
| [mcp-1c-external](skills/mcp-1c-external/SKILL.md) | Подготовить EPF или ERF |
| [mcp-1c-debug](skills/mcp-1c-debug/SKILL.md) | Сопоставить стек и журналы |
| [mcp-1c-performance](skills/mcp-1c-performance/SKILL.md) | Проверить циклы, блокировки и время запросов |
| [mcp-1c-review](skills/mcp-1c-review/SKILL.md) | Проверить изменения относительно HEAD |
| [mcp-1c-upgrade](skills/mcp-1c-upgrade/SKILL.md) | Сравнить выгрузки до и после обновления |
| [mcp-1c-testing](skills/mcp-1c-testing/SKILL.md) | Разобрать результаты YAxUnit и SARIF |

## Примеры вызовов MCP

```json
{"method":"resources/read","jsonrpc":"2.0","id":1,"params":{"uri":"mcp-1c://skills/mcp-1c-debug"}}
{"method":"prompts/get","jsonrpc":"2.0","id":2,"params":{"name":"mcp-1c-upgrade","arguments":{"task":"После обновления исчезло право чтения заказов"}}}
{"method":"tools/call","jsonrpc":"2.0","id":3,"params":{"name":"compare_configurations","arguments":{"base":"before","other":"after","query":"Document.Заказ"}}}
{"method":"tools/call","jsonrpc":"2.0","id":4,"params":{"name":"workflow_check","arguments":{"base":"after","mode":"performance","path":"CommonModules/Demo/Ext/Module.bsl"}}}
```

В примере нужны две подключённые выгрузки. При одной базе опустите base. В workflow_check задайте limit для каждого отчёта, по умолчанию 20. Следующие страницы запрашивайте отдельными командами из [справочника](TOOLS.md).

## XML и PowerShell

Встроенные xml_validate и xml_patch работают с текстом в памяти. Первый проверяет корень и часть правил структуры. Проверяются дубли атрибутов и команд формы, наборы и поля СКД, имена объектов и значения прав, UUID и имя метаданных, назначение расширения. Возвращаются error_count и первые 50 ошибок со строками. Повреждённый XML даёт ошибку вызова. valid=true относится только к этим проверкам.

Для xml_patch укажите путь от корня по локальным именам элементов, без префиксов пространств имён. Замена требует одного листового элемента с точным непустым текстом expected. Сравнение учитывает регистр. Значение replacement передавайте без XML-экранирования. Вернувшийся content проверьте перед записью. При наличии feature project можно сохранить копию через external_edit с исходным expected_sha256.

```json
{"kind":"role","content":"<Rights><object><name>Catalog.A</name></object></Rights>","path":"Rights/object/name","expected":"Catalog.A","replacement":"Catalog.B"}
```

Для генерации и сложного редактирования доступен отдельный [пакет cc-1c-skills](https://github.com/Nikolay-Shirokov/cc-1c-skills/tree/081855f072c3d297df4cd2a894abf316997f1a01) под MIT. Установщик проверяет SHA-256 закреплённого ZIP и извлекает PowerShell, документацию и сопутствующие файлы в новую папку. Для автономной установки укажите -Archive с тем же архивом. Пакет не запускается сервером. Скрипты запускайте на доверенных копиях, они могут менять файлы, базы и настройки публикации.

```powershell
$pack = ./scripts/Install-1CXmlTools.ps1 -Destination ./target/cc-1c
$tools = $pack.Skills
pwsh -NoProfile -File "$tools/form-validate/scripts/form-validate.ps1" -FormPath ./Form.xml
pwsh -NoProfile -File "$tools/skd-validate/scripts/skd-validate.ps1" -TemplatePath ./Template.xml
```

Внутри $tools доступны группы cf, meta, form, skd, role, cfe, subsystem, interface, mxl, xdto, epf, erf, db и управление веб-публикациями. Формат DSL и параметры смотрите в SKILL.md выбранного каталога. Подставляйте каталог конкретного навыка вместо CLAUDE_SKILL_DIR. Для операций с Конфигуратором нужна установленная платформа. Python и Node.js не устанавливаются. Для сетки изображения используйте image_grid сборки project. Браузерный web-test в пакет не входит.

## Регрессия

Для запуска YAxUnit в выделенной файловой базе служит scripts/Invoke-YAxUnit.ps1 с параметрами -Platform, -TestBase, -OutputDirectory и -CheckReport. Ключ -FailOnSkipped делает пропуски ошибкой. Для формирования SARIF используйте scripts/Invoke-Analysis.ps1.

Для проверки отображения тестовой публикации без Node.js запустите совместимый локальный ChromeDriver или EdgeDriver. Команда `./scripts/Test-WebClient.ps1 -Url http://localhost/demo/ -ExpectedText '1С' -Driver http://127.0.0.1:9515` открывает новый фоновый сеанс, ищет текст в body или заданном CSS-селекторе -Selector и закрывает сеанс. Для Edge укажите -Browser MicrosoftEdge. Проверка не вводит пароль и не взаимодействует с командами формы.

```powershell
./tests/skills.ps1
./tests/skills.ps1 -Archive ./target/cc.zip -Exe ./target/debug/mcp-1c-rust.exe
./scripts/Test-Reports.ps1 -JUnit ./results.xml -Sarif ./results.sarif -Since $start -FailOnSkipped
```

Первый тест проверяет установщики навыков и обработку JUnit. Второй дополнительно создаёт пять видов XML в новом каталоге target и проверяет их PowerShell и EXE. В последней команде $start фиксируется перед запуском тестов проекта. Скрипт проверяет готовые отчёты, завершает работу ошибкой при сбоях, отсутствии выполненных тестов или явных ошибках SARIF. Для проверки конкретной ревизии храните отчёты вместе с идентификатором сборки.
