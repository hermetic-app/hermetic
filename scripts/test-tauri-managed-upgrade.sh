#!/bin/sh
set -eu

new_app=${2:-$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)/apps/tauri/src-tauri/target/release/bundle/macos/Hermetic.app}
new_executable="$new_app/Contents/MacOS/hermetic-desktop"
root=$(mktemp -d /private/tmp/hermetic-tauri-managed.XXXXXX)
backup="${root}-service-backups"
bad_app=$(mktemp -d /private/tmp/hermetic-tauri-bad-upgrade.XXXXXX)
old_app_copy=
if [ -n "${1:-}" ]; then
  old_app=$1
else
  old_app_copy=$(mktemp -d /private/tmp/hermetic-tauri-old-app.XXXXXX)
  old_app="$old_app_copy/Hermetic.app"
  ditto "$new_app" "$old_app"
  printf '\nhermetic-fixture-old-helper\n' >> "$old_app/Contents/MacOS/operator-bridge"
fi
old_executable="$old_app/Contents/MacOS/hermetic-desktop"
label=
fresh_root=
fresh_label=
cleanup() {
  result=$?
  if [ -n "$fresh_label" ]; then
    launchctl bootout "gui/$(id -u)/$fresh_label" >/dev/null 2>&1 || true
  fi
  if [ -n "$label" ]; then
    launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
  fi
  rm -rf "$root" "$backup" "$bad_app"
  if [ -n "$old_app_copy" ]; then rm -rf "$old_app_copy"; fi
  if [ -n "$fresh_root" ]; then rm -rf "$fresh_root"; fi
  exit "$result"
}
trap cleanup EXIT HUP INT TERM

export HERMETIC_OPERATOR_RUNTIME_ROOT="$root"
export HERMETIC_OPERATOR_FAKE_SECRETS=1
"$old_executable" --ensure-service >/dev/null
label=$(plutil -extract Label raw -o - "$root/launch-agent.plist")
old_helper=$(plutil -extract ProgramArguments.0 raw -o - "$root/launch-agent.plist")
stale_digest=$(printf 'stale helper fixture' | shasum -a 256 | cut -c 1-24)
stale_helper="$root/helpers/operator-bridge-$stale_digest"
printf 'stale helper fixture' > "$stale_helper"
chmod 700 "$stale_helper"

capture_files=${HERMETIC_FIXTURE_CAPTURE_FILES:-0}
case "$capture_files" in
  ''|*[!0-9]*) echo 'HERMETIC_FIXTURE_CAPTURE_FILES must be a nonnegative integer' >&2; exit 1 ;;
esac
if [ "$capture_files" -gt 0 ]; then
  python3 - "$root/captures" "$capture_files" <<'PY'
import pathlib
import sys
import os

root = pathlib.Path(sys.argv[1])
for index in range(int(sys.argv[2])):
    directory = root / f"run-{index // 60:04d}"
    directory.mkdir(mode=0o700, exist_ok=True)
    capture = directory / f"capture-{index:06d}"
    capture.write_bytes(b"synthetic capture fixture\n")
    os.chmod(capture, 0o600)
PY
fi

python3 - "$root/hermetic.sqlite3" <<'PY'
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
connection.execute("""INSERT INTO runs(id, version_id, environment_revision_id, host_id,
    shell_path, shell_version, shell_flags_json, initial_cwd, synthetic_disposable,
    lifecycle, controller_readiness, advancement, capture_state, manual_enabled, created_at)
    VALUES ('upgrade-active-fixture', 'fixture-version', 'fixture-environment', 'fixture-host',
    '/bin/bash', 'fixture', '[]', '/private/tmp', 1,
    'active', 'ready', 'paused', 'limited', 0, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))""")
connection.commit()
PY
if "$new_executable" --ensure-service-managed >"$root/active.out" 2>&1; then
  echo 'nonterminal run did not defer update' >&2
  exit 1
fi
grep -q 'service update waiting:' "$root/active.out"
grep -q '1 nonterminal run(s); first run upgrade- (paused)' "$root/active.out"
test "$("$new_executable" --ensure-service-operator)" = 'operator service available; update pending'
test "$(plutil -extract ProgramArguments.0 raw -o - "$root/launch-agent.plist")" = "$old_helper"
test -f "$stale_helper"
python3 - "$root/hermetic.sqlite3" <<'PY'
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
connection.execute("DELETE FROM runs WHERE id = 'upgrade-active-fixture'")
connection.commit()
PY

python3 - "$root/hermetic.sqlite3" <<'PY'
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
connection.execute("INSERT INTO operator_effect_receipts(idempotency_key, command_sha256, state, created_at) VALUES ('upgrade-fixture', 'fixture', 'pending', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))")
connection.commit()
PY
if "$new_executable" --ensure-service-managed >"$root/deferred.out" 2>&1; then
  echo 'pending receipt did not defer update' >&2
  exit 1
fi
grep -q 'service update waiting:' "$root/deferred.out"
grep -q '1 unfinished receipt(s)' "$root/deferred.out"
test "$("$new_executable" --ensure-service-operator)" = 'operator service available; update pending'
test "$(plutil -extract ProgramArguments.0 raw -o - "$root/launch-agent.plist")" = "$old_helper"
python3 - "$root/hermetic.sqlite3" <<'PY'
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
connection.execute("DELETE FROM operator_effect_receipts WHERE idempotency_key = 'upgrade-fixture'")
connection.commit()
PY

python3 - "$root/hermetic.sqlite3" <<'PY'
import sqlite3
import sys

connection = sqlite3.connect(sys.argv[1])
connection.execute("""INSERT INTO runs(id, version_id, environment_revision_id, host_id,
    shell_path, shell_version, shell_flags_json, initial_cwd, synthetic_disposable,
    lifecycle, controller_readiness, advancement, capture_state, manual_enabled, created_at)
    VALUES ('upgrade-prepared-fixture', 'fixture-version', 'fixture-environment', 'fixture-host',
    '/bin/bash', 'fixture', '[]', '/private/tmp', 1,
    'created', 'starting', 'awaiting_approval', 'limited', 0, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))""")
connection.commit()
PY

"$new_executable" --ensure-service-managed >/dev/null
test "$("$new_executable" --ensure-service-operator)" = 'operator service ready'
new_helper=$(plutil -extract ProgramArguments.0 raw -o - "$root/launch-agent.plist")
test "$new_helper" != "$old_helper"
test -f "$new_helper"
test -f "$old_helper"
test ! -e "$stale_helper"
test -f "$backup"/upgrade-*/hermetic.sqlite3
test -f "$backup"/upgrade-*/launch-agent.plist
test -f "$backup"/upgrade-*/operator.credential
if [ "$capture_files" -gt 0 ]; then
  python3 - "$backup"/upgrade-*/captures "$capture_files" <<'PY'
import pathlib
import stat
import sys

root = pathlib.Path(sys.argv[1])
for index in range(int(sys.argv[2])):
    capture = root / f"run-{index // 60:04d}" / f"capture-{index:06d}"
    assert capture.read_bytes() == b"synthetic capture fixture\n"
    assert stat.S_IMODE(capture.stat().st_mode) == 0o600
PY
fi
test "$(sqlite3 -readonly "$root/hermetic.sqlite3" "SELECT lifecycle || '/' || advancement || '/' || revision FROM runs WHERE id = 'upgrade-prepared-fixture'")" = 'created/awaiting_approval/0'
"$new_executable" --ensure-service-managed >/dev/null

ditto "$new_app" "$bad_app/Hermetic.app"
bad_helper="$bad_app/Hermetic.app/Contents/MacOS/operator-bridge"
cat > "$bad_helper" <<'SH'
#!/bin/sh
sqlite3 "$1" 'CREATE TABLE upgrade_probe(value INTEGER); PRAGMA user_version = 13;'
touch "$1.bad-helper-ran"
exit 1
SH
chmod 700 "$bad_helper"
if "$bad_app/Hermetic.app/Contents/MacOS/hermetic-desktop" --ensure-service-managed >"$root/failed.out" 2>&1; then
  echo 'unhealthy helper update unexpectedly succeeded' >&2
  exit 1
fi
grep -q 'old helper restored' "$root/failed.out"
test -f "$root/hermetic.sqlite3.bad-helper-ran"
test "$(sqlite3 "$root/hermetic.sqlite3" 'PRAGMA user_version;')" = 13
test "$(sqlite3 "$root/hermetic.sqlite3" "SELECT count(*) FROM sqlite_master WHERE name = 'upgrade_probe';")" = 0
test "$(plutil -extract ProgramArguments.0 raw -o - "$root/launch-agent.plist")" = "$new_helper"
"$new_executable" --ensure-service-managed >/dev/null

cp "$root/launch-agent.plist" "$root/saved-agent.plist"
python3 - "$root/launch-agent.plist" <<'PY'
import plistlib
import sys

with open(sys.argv[1], 'rb') as file:
    agent = plistlib.load(file)
agent['RunAtLoad'] = False
with open(sys.argv[1], 'wb') as file:
    plistlib.dump(agent, file)
PY
if "$new_executable" --ensure-service-managed >"$root/tampered.out" 2>&1; then
  echo 'edited launch agent was accepted' >&2
  exit 1
fi
grep -q 'manual review is required' "$root/tampered.out"
mv "$root/saved-agent.plist" "$root/launch-agent.plist"
"$new_executable" --ensure-service-managed >/dev/null
fresh_root=$(mktemp -d /private/tmp/hermetic-tauri-fresh.XXXXXX)
export HERMETIC_OPERATOR_RUNTIME_ROOT="$fresh_root"
"$new_executable" --ensure-service-managed >/dev/null
fresh_label=$(plutil -extract Label raw -o - "$fresh_root/launch-agent.plist")
test -S "$fresh_root/ipc/operator.sock"
echo 'disposable managed service fresh install, upgrade, defer, rollback, tamper refusal, and repeat attach passed'
