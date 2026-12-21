#!/usr/bin/env bash
set -euo pipefail
if [ "$#" -eq 0 ]; then
  echo "usage: private-keyring.sh COMMAND [ARGS...]" >&2
  exit 2
fi
exec dbus-run-session -- bash -c '
  home=$(mktemp -d)
  export HOME="$home" XDG_DATA_HOME="$home/data" XDG_CONFIG_HOME="$home/config" XDG_RUNTIME_DIR="$home/run"
  mkdir -p "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
  eval "$(printf pw | gnome-keyring-daemon --unlock --components=secrets)"
  status=0
  "$@" || status=$?
  rm -rf "$home"
  exit $status
' private-keyring "$@"
