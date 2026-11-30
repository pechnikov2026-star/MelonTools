# AGENTS.md — Melon Tools

Правила для агентов при работе с этим репозиторием.

## Что это

Melon Tools — приложение для macOS (Swift / Xcode) с отдельным Windows-портом. Репозиторий держит обе платформы плюс общие ресурсы, скрипты и упаковку.

```
MacOS/            macOS-проект: app/, build.sh, scripts/, patches/, _sources/
  MacOS/AGENTS.md   подробные правила по macOS-части (DMG, иконки, тесты, сборка)
Windows/          Windows-порт
shared/           общий код
assets/           иконки и изображения
packaging/        упаковка и дистрибутивы
scripts/          скрипты репозитория
docs/             документация
specs/            спецификации задач
```

macOS-часть — основная: её правила (DMG, кэш иконок, LaunchServices, тесты, сборка) лежат в `MacOS/AGENTS.md` и **обязательны** при работе внутри `MacOS/`.

## Команды (macOS, из `MacOS/`)

```bash
xcodebuild -project app/MelonTools.xcodeproj -scheme MelonTools \
  -configuration Debug -derivedDataPath "$HOME/Library/Developer/MelonTools" test

./build.sh    # полная сборка; версия из app/project.yml; DMG в MacOS/ (delivery/ заполняется вручную)
```

Установка: `ditto` из Release-build в `/Applications/Melon Tools.app`, затем `xattr -dr com.apple.quarantine`.

## Правила

- Не создавать `*.md` и README без явной просьбы. Спеки — в `specs/`.
- Не коммитить артефакты сборки: `build/`, `*.dmg`, `*.xcarchive`, `DerivedData`, `node_modules`.
- **DMG и копии приложения:** после установки из DMG извлекать том (`hdiutil detach /Volumes/…`) — смонтированный образ macOS считает ещё одной копией приложения и дёргает кэш иконок. Старые DMG (`MelonTools-1.4.0.dmg` и старше) не открывать — внутри старые версии со старой иконкой.
- **«Отставшая» иконка = кэш IconServices:** `touch "/Applications/Melon Tools.app" && killall Dock && killall Finder`, плюс `~/Library/Caches/com.apple.iconservices*`.
- **Призраки в LaunchServices:** проверка `lsregister -dump | grep -i melon`; все пути кроме `/Applications/Melon Tools.app` снимать через `lsregister -u <путь>`.
- **Запущенный процесс:** путь содержит пробел (`Melon Tools.app`), поэтому `pgrep MelonTools` не находит — искать паттерн `Tools.app/Contents/MacOS/MelonTools`.
- `MacOS/_sources/` — вендоренные исходники (включая CLIProxyAPI со своим `AGENTS.md`); не править их без явной задачи, изменения оформлять патчами в `MacOS/patches/`.
- Windows-часть не ломать правками общих файлов в `shared/`: проверять обе платформы, если меняется общий код.

## Границы

Работать только внутри `/Volumes/Z Slim/MelonTools`. Это папка проекта. Не создавать, не изменять и не удалять файлы за её пределами.

- Не выходить в домашнюю папку, `~/Desktop`, `~/Documents`, `~/.local/share`, `~/Library`, `/tmp` (кроме эфемерных файлов), соседние папки и `default-workspace` агента.
- Изолированные checkout'ы для задач делать только внутри проекта: `.worktrees/<task>`. Не создавать worktree и клоны за пределами этой папки.
- Кэши инструментов (`npm_config_cache`, `PLAYWRIGHT_BROWSERS_PATH`, `XDG_CACHE_HOME`) направлять внутрь проекта, а не в домашнюю папку.
- Перед работой убедиться, где находишься: `pwd` должен указывать на эту папку.
- Временные файлы ОС (`/tmp`, `TMPDIR`) допустимы только как эфемерные: скачанный архив, лог команды, одноразовый скрипт. В них нельзя вести разработку, хранить исходники или размещать worktree.
- Если задача требует выйти за пределы этой папки, остановиться и спросить разрешение.
