<p align="center">
  <img src="assets/bmstu-logo-card.png" alt="МГТУ им. Н. Э. Баумана" width="230">
  <img src="assets/it7-logo.svg" alt="ИТ7 — неофициальная адаптация" width="230">
</p>

# IU7fmt

**IU7 Formatter** — форматтер исходного кода на C по правилам кафедры ИУ7/ИТ7 МГТУ им. Н. Э. Баумана, написанный на Rust.

[![Rust](https://img.shields.io/badge/language-Rust-orange?logo=rust)](https://www.rust-lang.org/) [![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue)](LICENSE) [![CI](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml/badge.svg)](https://github.com/Yun04kaGasai/IU7fmt/actions/workflows/ci.yml)

**Русский** · [English](README.en.md) · [简体中文](README.zh-CN.md)

Приводи лабораторные работы к принятому стилю до отправки на автотесты. IU7fmt сочетает профиль clang-format, исправление пробелов по диагностике оригинального CodeChecker и проверку сохранности исходных токенов.

> Независимый студенческий проект, не официальный сервис кафедры.

## Быстрый старт

```bash
iu7fmt check main.c
iu7fmt diff main.c
iu7fmt fix main.c
iu7fmt fix --backup .
iu7fmt check -I include .
iu7fmt doctor
```

| Команда | Результат |
| --- | --- |
| `check` | Проверяет исходники и сообщает о нарушениях, не записывает файлы. |
| `diff` | Показывает изменения и оставшиеся замечания, не записывает файлы. |
| `fix` | Применяет проверенные исправления на месте. |
| `doctor` | Проверяет доступность LLVM и локального CodeChecker. |

Принимает файлы `.c` и `.h`, а также каталоги; без путей используется текущий каталог. Параметр `--backup` сохраняет оригинал в `.iu7fmt.bak`; `-I` задаёт дополнительные пути к заголовкам.

## Пример

**До / Before / 格式化前**

```c
int sum(int a,int b){int result=a+b;return result;}
```

**После / After / 格式化后**

```c
int sum(int a, int b)
{
    int result = a + b;
    return result;
}
```

## Установка

Выбери нативный пакет своей системы в [Releases](https://github.com/Yun04kaGasai/IU7fmt/releases). Сборки создаются GitHub Actions для тегов `vX.Y.Z`; ручной запуск workflow создаёт артефакты без публикации релиза.

| Система | Пакет | Установка |
| --- | --- | --- |
| Debian / Ubuntu | `.deb` (x86-64, ARM64) | `sudo apt install ./пакет.deb` |
| Fedora / RHEL / openSUSE | `.rpm` (x86-64, ARM64) | `sudo dnf install ./пакет.rpm` / `sudo zypper install ./пакет.rpm` |
| Arch Linux / ARM-производные | `.pkg.tar.zst` | `sudo pacman -U ./пакет.pkg.tar.zst` |
| Alpine | `.apk` (x86-64, ARM64) | `sudo apk add --allow-untrusted ./пакет.apk` после проверки SHA-256 |
| macOS | `.pkg` (Intel / Apple Silicon) | Открыть через Installer |
| Windows 10/11 | `Setup.exe` (x64 / ARM64) | Запустить установщик; команда добавляется в PATH по выбору пользователя |
| Gentoo / NixOS | Рецепты сборки | См. [packaging](packaging) |

Linux-бинарники статически скомпонованы с musl, но для работы нужны LLVM/Clang, clang-format 19+ и локальная копия CodeChecker. Нативные Linux-пакеты объявляют зависимости; доступность подходящих версий LLVM зависит от дистрибутива. Пакеты пока не подписаны, macOS PKG не нотарифицирован, Windows Setup не подписан Authenticode. Проверяй опубликованный `SHA256SUMS.txt`.

### Homebrew (macOS)

```sh
brew tap Yun04kaGasai/iu7fmt https://github.com/Yun04kaGasai/IU7fmt.git
brew install Yun04kaGasai/iu7fmt/iu7fmt
```

Обновление: `brew update && brew upgrade Yun04kaGasai/iu7fmt/iu7fmt`. Формула находится в этом же репозитории. На Apple Silicon LLVM и Python установятся автоматически. На Intel (Homebrew Tier 3) используется готовый проверенный бинарник, а LLVM 19+ и Python 3 нужно установить отдельно. CodeChecker подключается отдельно:

```sh
python3 "$(brew --prefix iu7fmt)/share/iu7fmt/setup-checker.py" /путь/к/CodeChecker-master.zip
iu7fmt doctor
```

### Первый запуск

Оригинальный CodeChecker не распространяется вместе с IU7fmt: в предоставленном архиве не было явной лицензии на его распространение. Получи архив самостоятельно на [GitLab кафедры](https://git.iu7.bmstu.ru/IU7-Projects/CodeChecker), затем подготовь его локально. Нужны Python 3 и C++ компилятор; исходный архив не меняется.

**Linux:**

```bash
python3 /usr/share/iu7fmt/setup-checker.py /путь/к/CodeChecker-master.zip
iu7fmt doctor
```

**macOS:** установи LLVM (`brew install llvm`) и инструменты разработчика C++ при необходимости. Помощник установки находится в `/usr/local/share/iu7fmt/setup-checker.py`.

**Windows:** установи LLVM (`winget install --id LLVM.LLVM -e`), Python и C++ Build Tools, затем в Developer PowerShell:

```powershell
python "$env:LOCALAPPDATA\Programs\IU7fmt\setup-checker.py" C:\path\CodeChecker-master.zip
iu7fmt doctor
```

Если CodeChecker уже собран, можно указать его корень переменной `IU7_CODECHECKER_ROOT`: там должны находиться `CodeChecker/CodeChecker.exe`, `CodeChecker/Rules.txt` и `std_headers/`. Тестируемая версия архива: `23aa447a55ada2cd2151d9a592522d4074738070`.

### Сборка из исходников

```bash
cargo build --locked --release
python3 packaging/setup-checker.py /путь/к/CodeChecker-master.zip
cargo test --locked
```

## Как устроен форматтер

1. **Check:** оригинальный CodeChecker проверяет стиль, дополнительно проверяются длина строк, табы и явно бесконечные циклы.
2. **Format:** профиль IU7 и диагностика CodeChecker исправляют пробелы, отступы, Allman-скобки, указатели, условные конструкции, switch, структуры и списки инициализации.
3. **Verify:** сравниваются C-токены, литералы, комментарии, директивы и результат `clang -E -P`. Если изменилось поведение препроцессора (например, `__LINE__` или stringify), запись отклоняется.
4. **Write:** исправленный файл записывается атомарно с сохранением прав, либо выводится diff.

Проверка не является доказательством эквивалентности всех конфигураций сборки. Переименование идентификаторов, перестановка include, изменение типов и логики намеренно не выполняются. Некоторые замечания требуют ручного исправления. Правила более новой закрытой автопроверки могут отличаться.

Коды возврата: **0** — проверка успешна; **1** — остались замечания или есть diff; **2** — техническая ошибка либо безопасное изменение невозможно.

## Разработка

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
./tests/smoke.sh
cargo doc --locked --no-deps --document-private-items --open
```

Интеграционные тесты на двух синтетических примерах показали снижение 70 нарушений до нуля, одинаковый вывод программы до/после, идемпотентность и отказ менять смысл макросов. Собственный тестовый набор кафедры не входит в проект.

## Лицензия и благодарности

Код проекта распространяется по [GPL-3.0](LICENSE); [лицензии зависимостей](THIRD_PARTY_NOTICES.md) указаны отдельно. Благодарность Александру Ермишечкину и Ашоту Авагяну, разработчикам оригинального CodeChecker.

Источники эмблем: [МГТУ / BMSTU](https://bmstu.ru/assets/images/logo/logo.png) · [ИУ7 / IU7](https://iu7.bmstu.ru/wp-content/uploads/2021/12/iu7_logo.svg). Обозначение ИТ7 — неофициальная адаптация эмблемы ИУ7; логотипы принадлежат соответствующим правообладателям и не являются частью лицензии на код проекта.
