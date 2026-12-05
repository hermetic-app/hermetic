#!/bin/sh
set -eu

usage='usage: upgrade-tauri-macos-service.sh [--check] [APP_PATH [RUNTIME_ROOT]]'
check_only=0
if [ "${1:-}" = --check ]; then check_only=1; shift; fi
if [ "$#" -gt 2 ]; then echo "$usage" >&2; exit 2; fi

app=${1:-/Applications/Hermetic.app}
root=${2:-"$HOME/Library/Application Support/Hermetic"}
normal_root="$HOME/Library/Application Support/Hermetic"
if [ "$root" != "$normal_root" ]; then
  case "$root" in
    /private/tmp/hermetic-tauri-upgrade.*) ;;
    *) echo 'only the normal runtime root or a disposable upgrade fixture is supported' >&2; exit 1 ;;
  esac
  if [ "${HERMETIC_OPERATOR_FAKE_SECRETS:-}" != 1 ]; then
    echo 'the disposable upgrade fixture requires fake secrets' >&2
    exit 1
  fi
fi

umask 077
test -d "$app"
test -x "$app/Contents/MacOS/hermetic-desktop"
test -x "$app/Contents/MacOS/operator-bridge"
test "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist")" = com.hermetic.operator
test "$(stat -f %Su "$root")" = "$(id -un)"
test "$(stat -f %Lp "$root")" = 700
plist="$root/launch-agent.plist"
database="$root/hermetic.sqlite3"
credential="$root/ipc/operator.credential"
test -f "$plist"
test -f "$database"
test -f "$credential"
test "$(stat -f %Lp "$plist")" = 600
test "$(stat -f %Lp "$credential")" = 600

label=$(plutil -extract Label raw -o - "$plist")
old_helper=$(plutil -extract ProgramArguments.0 raw -o - "$plist")
case "$old_helper" in
  "$root"/helpers/operator-bridge-*) ;;
  *) echo 'existing agent does not use an installed Hermetic helper' >&2; exit 1 ;;
esac
test -x "$old_helper"
new_digest=$(shasum -a 256 "$app/Contents/MacOS/operator-bridge" | awk '{print substr($1, 1, 24)}')
new_helper="$root/helpers/operator-bridge-$new_digest"
if [ "$old_helper" = "$new_helper" ]; then
  echo 'the installed helper already matches; inspect the agent configuration before changing it' >&2
  exit 1
fi

nonterminal_runs=$(sqlite3 -readonly "$database" "select count(*) from runs r where r.lifecycle not in ('finished','interrupted') and (r.lifecycle != 'created' or exists (select 1 from approvals a where a.run_id = r.id) or exists (select 1 from step_attempts s where s.run_id = r.id));")
pending_receipts=$(sqlite3 -readonly "$database" "select count(*) from operator_effect_receipts where state != 'completed';")
pending_jobs=$(sqlite3 -readonly "$database" "select count(*) from deletion_jobs where state != 'completed';")
if [ "$nonterminal_runs" != 0 ] || [ "$pending_receipts" != 0 ] || [ "$pending_jobs" != 0 ]; then
  echo "service switch refused: $nonterminal_runs nonterminal runs, $pending_receipts pending receipts, $pending_jobs pending deletion jobs" >&2
  exit 1
fi

target="gui/$(id -u)/$label"
launchctl print "$target" >/dev/null
echo "current helper: $(basename "$old_helper")"
echo "new helper:     $(basename "$new_helper")"
echo "preconditions: no nonterminal runs or pending receipts/jobs"
if [ "$check_only" = 1 ]; then exit 0; fi

if [ "$root" = "$normal_root" ]; then
  backup_parent="$HOME/Library/Application Support/Hermetic-service-backups"
  mkdir -m 700 -p "$backup_parent"
  backup=$(mktemp -d "$backup_parent/upgrade.XXXXXX")
else
  backup=$(mktemp -d /private/tmp/hermetic-tauri-upgrade-backup.XXXXXX)
fi
stopped=0
switched=0
prune_backups() {
  if [ "$root" != "$normal_root" ]; then return; fi
  for candidate in "$backup_parent"/upgrade-* "$backup_parent"/upgrade.??????; do
    if [ "$candidate" = "$backup" ] || [ ! -d "$candidate" ] || [ -L "$candidate" ]; then continue; fi
    case "$(basename "$candidate")" in
      upgrade-????????-????-????-????-????????????) case "$(basename "$candidate")" in *[!0-9a-fA-F-]*) continue ;; esac ;;
      upgrade.??????) case "$(basename "$candidate")" in *[!0-9A-Za-z.]* ) continue ;; esac ;;
      *) continue ;;
    esac
    if [ "$(stat -f %Su "$candidate")" != "$(id -un)" ] || [ "$(stat -f %Lp "$candidate")" != 700 ]; then continue; fi
    if [ ! -f "$candidate/hermetic.sqlite3" ] || [ -L "$candidate/hermetic.sqlite3" ]; then continue; fi
    rm -R "$candidate" || echo "could not remove old service backup: $candidate" >&2
  done
}
rollback() {
  result=$?
  trap - EXIT HUP INT TERM
  if [ "$result" -ne 0 ] && [ "$stopped" = 1 ]; then
    launchctl bootout "$target" >/dev/null 2>&1 || true
    if [ "$switched" = 1 ]; then
      if [ -f "$plist" ]; then mv "$plist" "$backup/failed-new-launch-agent.plist"; fi
      cp -p "$backup/launch-agent.plist" "$plist"
    fi
    if ! launchctl bootstrap "gui/$(id -u)" "$plist"; then
      echo "old service could not be restarted; backup: $backup" >&2
    else
      prune_backups
    fi
  fi
  exit "$result"
}
trap rollback EXIT HUP INT TERM

launchctl bootout "$target"
stopped=1
sqlite3 -readonly "$database" ".backup \"$backup/hermetic.sqlite3\""
cp -p "$plist" "$backup/launch-agent.plist"
cp -p "$credential" "$backup/operator.credential"
ditto "$root/captures" "$backup/captures"
if [ -d "$root/mcp-clients" ]; then ditto "$root/mcp-clients" "$backup/mcp-clients"; fi
mv "$plist" "$backup/retired-launch-agent.plist"
switched=1

(
  export HERMETIC_OPERATOR_RUNTIME_ROOT="$root"
  unset HERMETIC_OPERATOR_SOCKET HERMETIC_OPERATOR_CREDENTIAL_FILE HERMETIC_OPERATOR_REAL_KEYCHAIN_FIXTURE
  if [ "$root" = "$normal_root" ]; then unset HERMETIC_OPERATOR_FAKE_SECRETS; fi
  "$app/Contents/MacOS/hermetic-desktop" --ensure-service
)
test "$(plutil -extract ProgramArguments.0 raw -o - "$plist")" = "$new_helper"
launchctl print "$target" >/dev/null
prune_backups
echo "service switch complete; private backup: $backup"
