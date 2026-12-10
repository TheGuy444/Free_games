#!/usr/bin/env sh
# Fails if Cargo.lock contains any package that is not one of our workspace crates.
# war-rts is std-only by design.
set -eu
cd "$(dirname "$0")/.."
cargo metadata --format-version 1 --offline >/dev/null 2>&1 || cargo generate-lockfile
allowed="war-core war-cli war-server"
bad=""
for name in $(grep '^name = ' Cargo.lock | sed 's/name = "\(.*\)"/\1/'); do
  case " $allowed " in
    *" $name "*) ;;
    *) bad="$bad $name" ;;
  esac
done
if [ -n "$bad" ]; then
  echo "External dependencies are not allowed:$bad" >&2
  exit 1
fi
echo "OK: zero external dependencies"
