#!/usr/bin/env bash
# Build both binaries and test with a new HiveDB copy. The original Hive must be stopped.
# Usage: packaging/linux/run-rust-test.sh [Rune arguments, e.g. --check or --chat "hola"]
# HIVE_HOME selects the SOURCE profile; the launched app always uses the isolated copy.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SOURCE="${HIVE_HOME:-$HOME/.hiverust}"
# HIVE_SDK_PATH: usar un SDK local (desarrollo del gateway); si no, el publicado en crates.io.
if [ -n "${HIVE_SDK_PATH:-}" ]; then
  cargo build --locked --manifest-path "$HIVE_SDK_PATH/Cargo.toml" -p hive-gateway-rust
  GATEWAY="$HIVE_SDK_PATH/target/debug/hive-gateway-rust"
else
  GATEWAY="$("$ROOT/scripts/fetch-gateway.sh")"
fi
cargo build --locked --manifest-path "$ROOT/Cargo.toml" --bin hive-desktop-rune
TEST_PARENT="$(mktemp -d "${TMPDIR:-/tmp}/hive-rune-rust.XXXXXX")"
TEST_PROFILE="$TEST_PARENT/profile"
env -u HIVE_DB_PATH "$GATEWAY" --prepare-test-home "$SOURCE" "$TEST_PROFILE"
env -u HIVE_DB_PATH HIVE_HOME="$TEST_PROFILE" "$GATEWAY" --check-config
echo "Perfil de prueba: $TEST_PROFILE"
exec env -u HIVE_DB_PATH HIVE_HOME="$TEST_PROFILE" HIVE_GATEWAY_BIN="$GATEWAY" "$ROOT/target/debug/hive-desktop-rune" "$@"
