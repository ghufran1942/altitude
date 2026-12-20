#!/bin/bash
# Rehearsal of the off-site copy on one machine: both sides in Docker, on a
# private network, with temporary folders and a real pg_dump file.
# It does not touch real backups or a real installation.
set -euo pipefail
cd "$(dirname "$0")"

tmp="$(cd "$(mktemp -d)" && pwd -P)"   # -P: Docker on macOS needs the real path
net=offsite-test
pg=offsite-test-pg
src="$tmp/src" copies="$tmp/copies"
mkdir -p "$src/altitude" "$src/affine" "$copies" "$tmp/serve" "$tmp/pull"

export ALTITUDE_BACKUP_DIR="$src/altitude" AFFINE_BACKUP_DIR="$src/affine"
export SERVE_STATE_DIR="$tmp/serve" PULL_STATE_DIR="$tmp/pull" COPY_DIR="$copies"
export MAIN_HOST=serve OFFSITE_PORT=2222 PULL_KEEP_DAYS=30
export PULL_PUBLIC_KEY=placeholder
# Docker Desktop shows bind mounts as root's; on Linux the real owner is used.
[ "$(uname)" = Darwin ] && export SERVE_UID=1000

# Both projects join one test network, so the pull side reaches "serve:2222".
cat > "$tmp/net.yml" <<EOF
networks:
  default:
    name: $net
    external: true
EOF
serve() { docker compose -p offsite-test-serve -f serve.yml -f "$tmp/net.yml" "$@"; }
pull()  { docker compose -p offsite-test-pull -f pull.yml -f "$tmp/net.yml" "$@"; }
pull_once() { pull run --rm --no-deps -e PULL_ONCE=1 pull "$@" 2>&1; }

failed=0
pass() { echo "pass $1"; }
fail() { echo "FAIL $1"; failed=1; }

cleanup() {
  serve down >/dev/null 2>&1 || true
  pull down >/dev/null 2>&1 || true
  docker rm -f "$pg" >/dev/null 2>&1 || true
  docker network rm "$net" >/dev/null 2>&1 || true
  docker run --rm -v "$tmp":/t --entrypoint sh alpine:3.25 -c 'rm -rf /t/* /t/.[!.]*' >/dev/null 2>&1 || true
  rm -rf "$tmp" || true
}
trap cleanup EXIT

echo "== test backups"
docker network create "$net" >/dev/null
docker run -d --name "$pg" -e POSTGRES_PASSWORD=x pgvector/pgvector:pg16 >/dev/null
for _ in $(seq 1 30); do docker exec "$pg" pg_isready -U postgres -h 127.0.0.1 >/dev/null 2>&1 && break; sleep 1; done
docker exec "$pg" psql -U postgres -qc 'create table probe (x int); insert into probe values (42)'
docker exec "$pg" pg_dump -U postgres -Fc postgres > "$src/altitude/altitude-20261201T030000Z.dump"
cp "$src/altitude/altitude-20261201T030000Z.dump" "$src/affine/affine-20261201T030000Z.dump"
mkdir -p "$tmp/files/storage" && echo upload > "$tmp/files/storage/a.txt"
tar -czf "$src/affine/affine-20261201T030000Z.files.tar.gz" -C "$tmp/files" storage
echo "half written" > "$src/affine/affine-20261202T030000Z.dump.part"
chmod 600 "$src"/*/*

echo "== cloud side, first start"
docker compose -f pull.yml build -q >/dev/null 2>&1
out=$(pull_once || true)
echo "$out" | grep -q "pull:   ssh-ed25519 " && pass "pull prints its public key" || fail "no public key printed"
[ -f "$tmp/pull/id_ed25519.pub" ] && pass "pull keeps its key" || fail "pull key not kept"

echo "== main side"
PULL_PUBLIC_KEY="ssh-rsa AAAAB3Nza" serve run --rm --no-deps serve >"$tmp/bad.log" 2>&1 \
  && fail "serve accepts a key that is not ed25519" \
  || { grep -q "must start with ssh-ed25519" "$tmp/bad.log" && pass "serve refuses a key that is not ed25519" \
       || fail "serve fails for another reason: $(tail -1 "$tmp/bad.log")"; }
export PULL_PUBLIC_KEY="$(cat "$tmp/pull/id_ed25519.pub")"
serve up -d --wait >/dev/null 2>&1 && pass "serve starts and is healthy" || { fail "serve did not start"; serve logs; exit 1; }

echo "== first copy"
out=$(pull_once) && pass "pull run succeeds" || { fail "pull run failed"; echo "$out"; }
for f in altitude/altitude-20261201T030000Z.dump affine/affine-20261201T030000Z.dump affine/affine-20261201T030000Z.files.tar.gz; do
  cmp -s "$src/$f" "$copies/$f" && pass "copied: $f" || fail "not copied: $f"
done
[ ! -e "$copies/affine/affine-20261202T030000Z.dump.part" ] && pass "half-written .part file not copied" || fail ".part file copied"
echo "$out" | grep -c "copied and checked" | grep -qx 3 && pass "3 files checked" || fail "files not checked"
mode=$(stat -f %Lp "$copies/altitude/altitude-20261201T030000Z.dump" 2>/dev/null || stat -c %a "$copies/altitude/altitude-20261201T030000Z.dump")
[ "$mode" = 600 ] && pass "copies are private (600)" || fail "copies have mode $mode"
owner=$(stat -f %u "$copies/altitude/altitude-20261201T030000Z.dump" 2>/dev/null || stat -c %u "$copies/altitude/altitude-20261201T030000Z.dump")
[ "$owner" = "$(id -u)" ] && pass "copies belong to this user" || fail "copies belong to uid $owner"
[ -f "$tmp/pull/last-ok" ] && pass "success time recorded (health check)" || fail "no success time"
docker run --rm -v "$copies":/c:ro pgvector/pgvector:pg16 pg_restore -f - /c/altitude/altitude-20261201T030000Z.dump 2>/dev/null \
  | grep -q "^42$" && pass "copied dump holds the data" || fail "copied dump does not hold the data"

echo "== the pull key can only read"
ssh_opts='-i /state/id_ed25519 -p 2222 -o BatchMode=yes -o UserKnownHostsFile=/state/known_hosts'
pull run --rm --no-deps --entrypoint sh pull -c "echo x > /tmp/x; rsync -e 'ssh $ssh_opts' /tmp/x backup@serve:altitude/" >/dev/null 2>&1 \
  && fail "the pull key can write" || pass "the pull key cannot write"
pull run --rm --no-deps --entrypoint sh pull -c "ssh $ssh_opts backup@serve 'cat /etc/passwd'" 2>/dev/null | grep -q root \
  && fail "the pull key can run commands" || pass "the pull key cannot run commands"
pull run --rm --no-deps --entrypoint sh pull -c "rsync -e 'ssh $ssh_opts' backup@serve:../../etc/passwd /tmp/" >/dev/null 2>&1 \
  && fail "the pull key can read outside the backups" || pass "the pull key cannot read outside the backups"
pull run --rm --no-deps --entrypoint sh pull -c "ssh-keygen -q -t ed25519 -N '' -f /tmp/k; rsync -e 'ssh -i /tmp/k -p 2222 -o BatchMode=yes -o UserKnownHostsFile=/state/known_hosts' backup@serve:altitude/ /tmp/" >/dev/null 2>&1 \
  && fail "another key is accepted" || pass "another key is refused"

echo "== damaged file"
echo "not a dump" > "$src/affine/affine-20261202T030000Z.dump" && chmod 600 "$src/affine/affine-20261202T030000Z.dump"
out=$(pull_once) && fail "pull run succeeds with a damaged file" || pass "pull run fails with a damaged file"
echo "$out" | grep -q "FAIL affine/affine-20261202T030000Z.dump is damaged" && pass "damaged file reported" || fail "damaged file not reported"
[ -f "$copies/affine/affine-20261202T030000Z.dump.bad" ] && pass "damaged file kept as .bad" || fail "no .bad file"
rm "$src/affine/affine-20261202T030000Z.dump"

echo "== deleted on the main server, kept in the copy"
rm "$src/altitude/altitude-20261201T030000Z.dump"
touch -t 202501010300 "$copies/altitude/altitude-20250101T030000Z.dump"
echo "altitude/altitude-20250101T030000Z.dump" >> "$tmp/pull/verified"
out=$(pull_once) && pass "pull run succeeds again" || { fail "pull run failed"; echo "$out"; }
[ -f "$copies/altitude/altitude-20261201T030000Z.dump" ] && pass "copy kept after the main server deleted it" || fail "copy deleted with the source"
[ ! -e "$copies/altitude/altitude-20250101T030000Z.dump" ] && pass "copy older than PULL_KEEP_DAYS deleted" || fail "old copy not deleted"
grep -q 20250101 "$tmp/pull/verified" && fail "deleted copy still in the checked list" || pass "checked list forgets deleted copies"

echo
[ "$failed" = 0 ] && echo "all passed" || { echo "some checks failed"; exit 1; }
