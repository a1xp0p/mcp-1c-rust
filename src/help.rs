pub fn help() {
    println!(
        "mcp-1c-rust {} · сервер MCP для 1С\n",
        env!("CARGO_PKG_VERSION")
    );
    println!(
        "  --memory-dir КАТАЛОГ --memory-id КЛЮЧ [--memory-write]  Заметки и общие шаблоны. С --bases ключом служит имя базы.\n  MCP_1C_HBK — путь к локальному shcntx_ru.hbk."
    );
    println!(
        "  --index-dir КАТАЛОГ  Постоянный индекс SQLite и поиск fts. Абсолютный путь вне выгрузки.\n  --sarif ФАЙЛ  Диагностика bsl-analyzer. --junit ФАЙЛ  Результаты YAxUnit. Оба с --dump."
    );
    println!("  --export-docs XML НОВЫЙ_КАТАЛОГ  Создать README.md и описания объектов.");
    #[cfg(all(windows, feature = "gui"))]
    println!(
        r#"Визуальная настройка Windows
  --external-build ПЛАТФОРМА БАЗА XML НОВЫЙ_КАТАЛОГ  Собрать EPF/ERF.
  --external-dump ПЛАТФОРМА БАЗА ФАЙЛ НОВЫЙ_КАТАЛОГ  Выгрузить EPF/ERF.
  --external-run ПЛАТФОРМА БАЗА ФАЙЛ  Открыть доверенный EPF/ERF в 1С.
  --dump-extensions ПЛАТФОРМА ID НОВЫЙ_КАТАЛОГ  Выгрузить все CFE из базы через Конфигуратор.
  -gui, --gui                Открыть редактор. Запускается отдельно от stdio.
  --list-bases               Показать список запуска 1С в JSON и завершить работу.
  --credential UUID          Взять пароль из хранилища Windows по ссылке редактора.
  Базы 1С и установка        В -gui нажмите «Базы 1С на компьютере», отметьте базы.
                             Установка MCP_HTTPService требует отдельного подтверждения.
"#
    );
    println!(
        r#"Запуск
  mcp-1c-rust [--stdio] [параметры подключения] [диагностика]
  -h, --help                 Показать эту справку и выйти.
  --license                  Показать MIT и уведомления о сторонних материалах.
  --version                  Показать версию и выйти.
  --stdio                    JSON-RPC через stdin/stdout (по умолчанию).
  --no-mcp-env               Игнорировать переменные MCP_1C_*.
  Без источников доступны справка BSL и шаблоны форм.

Подключения
  --access read_only|full|execute    Доступ к 1С. По умолчанию только чтение. execute требует execute-1.
  --base URL                 Адрес HTTP-сервиса 1С (MCP_1C_BASE_URL).
                             Используйте HTTPS. HTTP передаёт данные без шифрования.
  --user ИМЯ                 Пользователь HTTP-сервиса (MCP_1C_USER).
  --password-env ИМЯ         Читать пароль из переменной MCP_1C_PASSWORD_… .
                             Без параметра используется MCP_1C_PASSWORD.
  --dump КАТАЛОГ             XML-выгрузка (MCP_1C_DUMP). Можно вместе с --base.
  --bases ФАЙЛ               JSON-массив именованных подключений, параметр base в вызовах.
                             Не совмещается с одиночным подключением и записью в проект.
  --request-timeout СЕК      Таймаут HTTP, 1–3600, обычно 30 (MCP_1C_REQUEST_TIMEOUT).
  --max-response-size МИБ    Лимит ответа, 1–512, обычно 16 (MCP_1C_MAX_RESPONSE_SIZE).
  --epf-port ПОРТ            Сопряжение EPF. 0 — свободный порт, нужен терминал stderr."#
    );
    #[cfg(feature = "project")]
    println!("  --project-root КАТАЛОГ     Разрешить запись файлов в доверенную копию проекта.");
    println!(
        r#"
Диагностика (по умолчанию выключена)
  --debug                    Журнал JSON Lines, четыре файла до 2 МиБ каждый.
  --debug-json               С --debug включать тела запросов и ответов до 64 КиБ.
                             Журнал может содержать конфиденциальную информацию.
  --verbose                  Писать события в stderr, в том числе через pipe.
  --quiet                    Отключить диагностический stderr, приоритет над --verbose.
  --log-file ПУТЬ            Файл записи или чтения. В Windows по умолчанию
                             %LOCALAPPDATA%\mcp-1c-rust\server.log.
  --export-log НОВЫЙ.json    Экспортировать отобранные события и выйти.
  --log-base ИМЯ             Отбор по базе (для одной базы — default).
  --log-tool ИМЯ             Отбор по имени инструмента.
  --log-level УРОВЕНЬ        Отбор по уровню DEBUG, INFO или ERROR.
  --log-search ТЕКСТ         Поиск по содержимому. Фильтры требуют --export-log.

Примеры
  mcp-1c-rust --stdio --no-mcp-env --dump "C:\Demo\XML"
  mcp-1c-rust --stdio --base https://example.org/demo/hs/mcp-1c --user reader
  mcp-1c-rust --stdio --bases "C:\Demo\bases.json" --debug --verbose
  mcp-1c-rust --export-log errors.json --log-level ERROR
  https://github.com/a1xp0p/mcp-1c-rust"#
    );
}
