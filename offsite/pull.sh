#!/bin/sh
# Cloud server: pull new backup files from the main server, check them, and
# keep them PULL_KEEP_DAYS days. Never deletes a copy because the main server
# deleted its file: retention here is independent.
#
#   PULL_ONCE=1   one run, then exit (exit code 1 if anything failed)
set -eu
umask 077

host="${MAIN_HOST:?set MAIN_HOST in offsite/.env (the main server tunnel address)}"
port="${MAIN_PORT:-2222}"
dirs="${PULL_DIRS:-altitude affine}"
every="${PULL_EVERY_HOURS:-6}"
keep="${PULL_KEEP_DAYS:-60}"
state=/state
copies=/copies

mkdir -p "$state"
if [ ! -f "$state/id_ed25519" ]; then
  ssh-keygen -q -t ed25519 -N '' -C "offsite-pull" -f "$state/id_ed25519"
fi
echo "pull: public key for PULL_PUBLIC_KEY on the main server:"
echo "pull:   $(cat "$state/id_ed25519.pub")"
touch "$state/verified"
owner=$(stat -c %u:%g "$copies")

ssh_cmd="ssh -i $state/id_ed25519 -p $port -o BatchMode=yes -o ConnectTimeout=20 \
  -o UserKnownHostsFile=$state/known_hosts -o StrictHostKeyChecking=accept-new"

check() {   # one file: is it complete and readable?
  case "$1" in
    *.dump)   pg_restore --list "$1" >/dev/null 2>&1 ;;
    *.tar.gz) gzip -t "$1" 2>/dev/null && tar -tzf "$1" >/dev/null 2>&1 ;;
    *)        return 0 ;;
  esac
}

run() {
  ok=1
  for d in $dirs; do
    mkdir -p "$copies/$d"
    # --exclude: files that backup.sh is still writing.
    if ! rsync -rt --chmod=D700,F600 --exclude='*.part' --exclude='.*' -e "$ssh_cmd" \
         "backup@$host:$d/" "$copies/$d/"; then
      echo "pull: FAIL could not copy $d from $host:$port"
      ok=0
    fi
  done

  # Check each new file once. A bad file is renamed to .bad; the next run
  # copies it again, so the warning repeats until the main server has a good one.
  for f in $(cd "$copies" && find . -type f \( -name '*.dump' -o -name '*.tar.gz' \) | sed 's#^\./##' | sort); do
    grep -qxF "$f" "$state/verified" && continue
    if check "$copies/$f"; then
      echo "$f" >> "$state/verified"
      echo "pull: copied and checked $f"
    else
      mv "$copies/$f" "$copies/$f.bad"
      echo "pull: FAIL $f is damaged; kept as $f.bad"
      ok=0
    fi
  done

  find "$copies" -type f -mtime "+$keep" -print -delete | sed 's#^#pull: deleted (older than '"$keep"' days) #'
  # Forget the deleted files.
  ( cd "$copies" && while IFS= read -r f; do if [ -f "$f" ]; then echo "$f"; fi; done < "$state/verified" ) > "$state/verified.new"
  mv "$state/verified.new" "$state/verified"
  chown -R "$owner" "$copies"

  if [ "$ok" = 1 ]; then
    date +%s > "$state/last-ok"
    echo "pull: done, $(find "$copies" -type f | wc -l) files in the copy"
  fi
  [ "$ok" = 1 ]
}

if [ "${PULL_ONCE:-}" = 1 ]; then run; exit; fi
while true; do
  if run; then sleep "$((every * 3600))"; else echo "pull: retry in 5 minutes"; sleep 300; fi
done
