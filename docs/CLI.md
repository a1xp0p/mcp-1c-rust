# Командная строка · pim-1c-mcp 2.9.2

[README](../README.md) · [Окно настройки](START-WINDOWS.md) · [Инструменты MCP](CATALOG.md)

Примеры соответствуют встроенной справке F1. Замените учебные пути и имена своими. Флаги подключения указывайте в `args` клиента, по одному элементу на каждое значение. Разовые команды выполняйте отдельно от `--stdio`.

[Запуск сервера](#запуск-сервера) · [Источники и доступ](#источники-и-доступ) · [Индекс, память и отчёты](#индекс-память-и-отчёты) · [Диагностика и экспорт журнала](#диагностика-и-экспорт-журнала) · [Разовые команды и Конфигуратор](#разовые-команды-и-конфигуратор)

## Запуск сервера

### `-gui, --gui`

Открывает редактор Windows в сборке с GUI. Запускайте отдельно от остальных параметров. Изменения в редакторе применятся к клиенту после обновления его конфигурации и перезапуска процесса.

```powershell
.\pim-1c-mcp.exe -gui
```

### `-h, --help`

Печатает краткую справку по параметрам этой сборки и завершает работу. Для полного описания используйте F1 в редакторе.

```powershell
.\pim-1c-mcp.exe --help
```

### `--license`

Печатает лицензию MIT проекта и уведомления о сторонних материалах из THIRD_PARTY_NOTICES.md, затем завершает работу. Тексты встроены в EXE.

```powershell
.\pim-1c-mcp.exe --license
```

### `--version`

Показывает версию исполняемого файла и завершает работу. Помогает убедиться, что клиент запускает нужную копию.

```powershell
.\pim-1c-mcp.exe --version
```

### `--stdio`

Запускает сервер JSON-RPC с обменом через стандартные потоки ввода и вывода. Это режим по умолчанию. При ручном запуске процесс ожидает запросов. Без базы доступны справка BSL, шаблоны и анализ переданного текста.

```powershell
.\pim-1c-mcp.exe --stdio --no-mcp-env
```

### `--no-mcp-env`

Игнорирует параметры подключений, индекса, лимитов и паролей из окружения MCP_1C_*. Именованная переменная пароля при этом недоступна. Настройка пути к справке платформы MCP_1C_HBK читается отдельно.

```powershell
.\pim-1c-mcp.exe --stdio --no-mcp-env --dump "D:\Моя база\XML"
```

## Источники и доступ

### `--base URL`

Адрес опубликованного сервиса 1С, переменная MCP_1C_BASE_URL. Используйте HTTPS, поскольку при HTTP учётные данные и содержимое передаются открыто. Можно сочетать с --dump. Несовместим с --bases и --epf-port.

```powershell
.\pim-1c-mcp.exe --base https://example.org/demo/hs/mcp-1c
```

### `--user ИМЯ`

Имя пользователя HTTP-сервиса. Переменная MCP_1C_USER. Доступ к объектам и данным ограничен правами этого пользователя, включая RLS.

```powershell
.\pim-1c-mcp.exe --base https://example.org/demo/hs/mcp-1c --user "Чтение MCP"
```

### `--password-env ИМЯ`

Берёт пароль HTTP из переменной с префиксом MCP_1C_PASSWORD_ и латинскими буквами, цифрами или подчёркиванием. Передавайте имя, а не значение пароля. По умолчанию используется MCP_1C_PASSWORD. Переменная должна быть доступна процессу клиента.

```powershell
.\pim-1c-mcp.exe --base https://example.org/demo/hs/mcp-1c --user reader --password-env MCP_1C_PASSWORD_DEMO
```

### `--credential UUID`

Читает пароль из хранилища учётных данных Windows. В редакторе выберите «Хранилище Windows» и запишите пароль для адреса и логина. В JSON попадёт идентификатор. При переносе на другой компьютер создайте запись заново. Не сочетайте с --password-env.

```powershell
.\pim-1c-mcp.exe --base https://example.org/demo/hs/mcp-1c --user reader --credential 12345678-1234-4234-8234-123456789abc
```

### `--access read_only, full или execute`

Режим execute доступен из CLI с защищённым HTTP-сервисом execute-1. Произвольный код может менять данные. Для одиночного HTTP-подключения по умолчанию действует read_only. Режим full включает создание, изменение и пометку на удаление при наличии совместимого расширения, роли MCP_Запись и прав 1С. Физическое удаление недоступно. Для списка укажите access в каждой записи.

```powershell
.\pim-1c-mcp.exe --base https://example.org/demo/hs/mcp-1c --access read_only
```

### `--request-timeout СЕКУНДЫ`

Время ожидания HTTP в секундах от 1 до 3600, обычно 30. Переменная MCP_1C_REQUEST_TIMEOUT. После таймаута записи проверьте её фактический результат перед повтором. Для --bases используйте поле timeout.

```powershell
.\pim-1c-mcp.exe --request-timeout 60
```

### `--max-response-size МИБ`

Ограничивает размер HTTP-ответа от 1 до 512 МиБ, обычно 16. Переменная MCP_1C_MAX_RESPONSE_SIZE. При превышении сократите выборку. Для --bases используйте поле max_mib.

```powershell
.\pim-1c-mcp.exe --max-response-size 32
```

### `--dump КАТАЛОГ`

Иерархическая выгрузка с Configuration.xml, контейнер расширений или проект EDT с src\Configuration\Configuration.mdo. Для EDT доступна базовая навигация и BSL. Переменная MCP_1C_DUMP. Можно работать без запущенной 1С.

```powershell
.\pim-1c-mcp.exe --dump "D:\Исходники\Торговля"
```

### `--bases ФАЙЛ`

JSON-массив подключений с уникальными именами name и источником base или dump. В вызовах MCP укажите base по имени. Поддерживает сравнение двух выгрузок. Не совмещайте с одиночным подключением, --project-root, --memory-id и файлами отчётов. Пароли в файле открытым текстом запрещены.

```powershell
.\pim-1c-mcp.exe --no-mcp-env --bases "D:\MCP\bases.json"
```

### `--epf-port ПОРТ`

Связь с открытой обработкой EPF на этом компьютере. Значение 0 выбирает свободный порт, допустимы 0–65535. Нужен локальный терминал stderr для одноразового кода на пять минут. Несовместим с HTTP и списком баз. Можно добавить выгрузку.

```powershell
.\pim-1c-mcp.exe --stdio --no-mcp-env --epf-port 0
```

## Индекс, память и отчёты

### `--index-dir КАТАЛОГ`

Абсолютный путь вне выгрузок. Включает сохранение индекса SQLite, графа вызовов и поиск FTS5. Базы разделены по корням выгрузок. Индекс содержит открытый текст BSL и метаданные. Ограничьте доступ. Без параметра и MCP_1C_INDEX_DIR используется память процесса.

```powershell
.\pim-1c-mcp.exe --dump D:\XML --index-dir D:\Private\Index
```

### `--memory-dir КАТАЛОГ`

Включает локальные заметки по базам и общие шаблоны запросов и BSL. Для чтения укажите существующий отдельный каталог. Для одного источника нужен ключ --memory-id. В списке баз ключ берётся из memory_id или имени подключения.

```powershell
.\pim-1c-mcp.exe --memory-dir D:\Private\Notes --memory-id demo
```

### `--memory-id КЛЮЧ`

Постоянный идентификатор заметок одиночного подключения. При смене ключа откроется другая область. В редакторе задаётся в «Подключениях», для EPF и справки — в разделе памяти. При --bases задайте уникальные ключи внутри JSON.

```powershell
.\pim-1c-mcp.exe --memory-dir D:\Private\Notes --memory-id trade
```

### `--memory-write`

Разрешает создание и удаление карточек в --memory-dir. При необходимости сервер создаст каталог. Без этого флага память доступна только для чтения. Разрешение действует независимо от режима доступа к данным 1С.

```powershell
.\pim-1c-mcp.exe --memory-dir D:\Private\Notes --memory-id demo --memory-write
```

### `--sarif ФАЙЛ`

Подключает готовый отчёт bsl-analyzer в формате SARIF для diagnostic_report. Укажите файл до 16 МиБ вместе с одиночной выгрузкой. В инструменте возможен отбор по пути модуля и правилу. Анализатор запускается отдельно.

```powershell
.\pim-1c-mcp.exe --dump D:\XML --sarif D:\Reports\bsl-analyzer.sarif
```

### `--junit ФАЙЛ`

Читает готовый XML-отчёт JUnit до 16 МиБ с результатами YAxUnit. Нужна одиночная выгрузка. Команда test_report с mode=failed покажет ошибки. Сервер самостоятельно не запускает тесты.

```powershell
.\pim-1c-mcp.exe --dump D:\XML --junit D:\Reports\junit.xml
```

### `--project-root КАТАЛОГ`

В сборке с компонентом project разрешает файловые операции в доверенной копии проекта, включая создание внешних обработок и отчётов. Не используйте для рабочей базы. Несовместим с --bases.

```powershell
.\pim-1c-mcp.exe --project-root "D:\Работа\Копия"
```

## Диагностика и экспорт журнала

### `--debug`

Включает локальный журнал JSON Lines с ротацией до четырёх файлов по 2 МиБ. Без флага запись отключена. Для просмотра откройте «Диагностика».

```powershell
.\pim-1c-mcp.exe --debug --log-file D:\Logs\server.log
```

### `--debug-json`

Добавляет параметры и результаты к событиям --debug. Крупные поля заменяются отметкой при превышении 64 КиБ. Свободный текст, код и данные могут содержать конфиденциальную информацию. Проверьте экспорт перед передачей.

```powershell
.\pim-1c-mcp.exe --debug --debug-json
```

### `--verbose`

Выводит диагностические события в stderr даже при перенаправлении потока. Подходит для журналов клиента и не занимает stdout протокола MCP.

```powershell
.\pim-1c-mcp.exe --verbose
```

### `--quiet`

Отключает диагностические сообщения в stderr. Имеет приоритет над --verbose. Запись журнала через --debug настраивается отдельно.

```powershell
.\pim-1c-mcp.exe --quiet
```

### `--log-file ПУТЬ`

Путь к журналу сервера для записи с --debug или чтения с --export-log. По умолчанию в Windows используется %LOCALAPPDATA%\pim-1c-mcp\server.log.

```powershell
.\pim-1c-mcp.exe --debug --log-file "D:\Logs\demo.log"
```

### `--export-log НОВЫЙ.json`

Выгружает события журнала в новый файл JSON и завершает работу. Укажите исходный журнал через --log-file или используйте стандартный путь. Можно комбинировать четыре фильтра ниже.

```powershell
.\pim-1c-mcp.exe --export-log D:\Reports\events.json
```

### `--log-base ИМЯ`

Фильтр экспорта по имени базы. Для одиночного подключения используйте default. Требует --export-log.

```powershell
.\pim-1c-mcp.exe --export-log base.json --log-base default
```

### `--log-tool ИМЯ`

Фильтр экспорта по имени инструмента MCP. Удобен для проверки длительности поиска или запросов. Требует --export-log.

```powershell
.\pim-1c-mcp.exe --export-log tools.json --log-tool search_code
```

### `--log-level УРОВЕНЬ`

Отбор по уровню DEBUG, INFO или ERROR при экспорте. Например, можно выгрузить только ошибки.

```powershell
.\pim-1c-mcp.exe --export-log errors.json --log-level ERROR
```

### `--log-search ТЕКСТ`

Поиск по содержимому событий при экспорте. Для фразы с пробелами используйте кавычки. Требует --export-log.

```powershell
.\pim-1c-mcp.exe --export-log slow.json --log-search "таймаут"
```

## Разовые команды и Конфигуратор

### `--export-docs ВЫГРУЗКА НОВЫЙ_КАТАЛОГ`

Создаёт документацию Markdown по объектам выгрузки и завершает работу. Нужен новый каталог с существующей родительской папкой. Запускайте отдельно.

```powershell
.\pim-1c-mcp.exe --export-docs D:\XML D:\Docs\Demo
```

### `--list-bases`

Выводит в JSON список локально зарегистрированных баз и найденных платформ Windows. Используйте идентификатор базы для выгрузки расширений и полный путь к платформе для команд внешних файлов.

```powershell
.\pim-1c-mcp.exe --list-bases
```

### `--dump-extensions ПЛАТФОРМА ID КАТАЛОГ`

Запускает Конфигуратор Windows для выгрузки расширений указанной базы в новый каталог. Путь к 1cv8.exe и ID базы возьмите из --list-bases. Нужны права и лицензия платформы.

```powershell
.\pim-1c-mcp.exe --dump-extensions "C:\Program Files\1cv8\8.3.27.2490\bin\1cv8.exe" ID D:\Out\Extensions
```

### `--external-build ПЛАТФОРМА БАЗА XML КАТАЛОГ`

Собирает EPF или ERF через Конфигуратор из корневого XML внешней обработки или отчёта. Укажите путь к 1cv8.exe, каталог файловой тестовой базы, исходный XML и новый каталог результата.

```powershell
.\pim-1c-mcp.exe --external-build D:\bin\1cv8.exe D:\Test D:\Work\Demo.xml D:\Out\Build
```

### `--external-dump ПЛАТФОРМА БАЗА ФАЙЛ КАТАЛОГ`

Выгружает EPF или ERF в исходники через Конфигуратор. Укажите платформу из --list-bases, каталог тестовой файловой базы, внешний файл и новый каталог результата.

```powershell
.\pim-1c-mcp.exe --external-dump D:\bin\1cv8.exe D:\Test D:\Work\Demo.epf D:\Out\Source
```

### `--external-run ПЛАТФОРМА БАЗА ФАЙЛ`

Открывает внешний файл через режим 1С:Предприятие с выполнением кода. Запускайте только доверенные EPF и ERF на тестовой файловой базе. Команда доступна в Windows с компонентом GUI.

```powershell
.\pim-1c-mcp.exe --external-run D:\bin\1cv8.exe D:\Test D:\Work\Demo.epf
```

## Скрипты для разработчика

Это отдельные операции из [каталога scripts](https://github.com/a1xp0p/pim-1c-mcp/tree/main/scripts). Клиенту MCP они автоматически не предоставляются. Для PowerShell используйте версию 7.2 или новее. Перед запуском проверьте параметры выбранного сценария из корня репозитория.

```powershell
Get-Command ./scripts/Test-Configuration.ps1 -Syntax
```

| Сценарий | Назначение |
|---|---|
| [Install-Skills](../scripts/Install-Skills.ps1) | Установить руководства для ИИ или собрать единый Markdown |
| [Install-1CXmlTools](../scripts/Install-1CXmlTools.ps1) | Подготовить внешние инструменты для XML из архива |
| [New-PrintForm](../scripts/New-PrintForm.ps1) | Подготовить печатную форму и макет |
| [Invoke-Analysis](../scripts/Invoke-Analysis.ps1) | Запустить анализатор на выгрузке и получить отчёт |
| [Invoke-YAxUnit](../scripts/Invoke-YAxUnit.ps1) | Запустить YAxUnit на тестовой базе |
| [Test-Reports](../scripts/Test-Reports.ps1) | Проверить результаты JUnit и SARIF |
| [Test-Configuration](../scripts/Test-Configuration.ps1) | Проверить полную выгрузку и при необходимости расширение через Конфигуратор |
| [Test-WebClient](../scripts/Test-WebClient.ps1) | Найти ожидаемый текст тестовой публикации через WebDriver |
| [Protect-Execution](../scripts/Protect-Execution.ps1) и [ExecutionGuard.bsl](../scripts/ExecutionGuard.bsl) | Подготовить проверку прав на выполнение кода в копии расширения |
| [Bench-Dump](../scripts/Bench-Dump.ps1) | Измерить скорость обработки XML и BSL |
| [Compare-Setup](../scripts/Compare-Setup.ps1), [compare_mcp.py](../scripts/compare_mcp.py), [compare_sections.py](../scripts/compare_sections.py) | Подготовить стенд и сравнить результаты анализа и чтения разделов |
| [Build-Package](https://github.com/a1xp0p/pim-1c-mcp/blob/main/scripts/Build-Package.ps1) | Собрать дистрибутив Windows x64 и контрольные суммы |
