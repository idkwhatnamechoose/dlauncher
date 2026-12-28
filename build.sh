#!/bin/bash

# Скрипт сборки DLauncher

echo "🔨 Сборка DLauncher..."

# Проверка наличия Rust
if ! command -v cargo &> /dev/null; then
    echo "❌ Cargo не найден!"
    echo ""
    echo "Установите Rust:"
    echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    echo ""
    exit 1
fi

# Сборка релизной версии
echo "📦 Сборка в режиме release..."
cargo build --release

if [ $? -eq 0 ]; then
    echo ""
    echo "✅ Сборка успешно завершена!"
    echo ""
    echo "Запустить лаунчер:"
    echo "  ./target/release/dlauncher"
    echo ""
else
    echo ""
    echo "❌ Ошибка сборки!"
    exit 1
fi
