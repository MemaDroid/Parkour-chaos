# Сборка

## Windows (exe)
1. Установи Rust (https://rustup.rs) и Visual Studio Build Tools («Разработка классических приложений на C++»).
2. `rustup default stable-x86_64-pc-windows-msvc`
3. `cargo build --release` -> `target/release/parkour-chaos.exe`

## Linux
```
sudo apt install build-essential libasound2-dev libx11-dev libxi-dev libgl1-mesa-dev libxkbcommon-dev
cargo build --release
./target/release/parkour-chaos
```
Для русского текста нужен шрифт DejaVu (`sudo apt install fonts-dejavu`) или файл `font.ttf` рядом с программой.

## Сборка в облаке (GitHub Actions)
После `git push` во вкладке **Actions** запустится сборка (`.github/workflows/build.yml`).
Готовые exe (Windows) и бинарник (Linux) лежат в Artifacts внизу страницы запуска.

## Android (APK)
Macroquad поддерживает Android через `cargo-quad-apk`:
```
docker run --rm -v "$(pwd)":/root/src -w /root/src notfl3/cargo-apk cargo quad-apk build --release
```
Перед этим игру нужно доработать под телефон:
- сенсорное управление (джойстик + кнопка прыжка + свайп камеры), сейчас только клавиатура и мышь;
- положить `font.ttf` в папку `assets` (системные пути Windows на Android не работают);
- сохранение в папку приложения.
