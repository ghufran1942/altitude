#!/bin/bash
# Backup and restore rehearsal for AFFiNE, in a temporary folder.
# It does not touch a real installation: own project name, own folders, own port.
#
# 1. Start AFFiNE, create the admin, add an uploaded file.
# 2. Run the backup service once.
# 3. Change the data after the backup.
# 4. restore.sh from the backup.
# 5. Check: the server answers, the admin can sign in, the file is back,
#    the change made after the backup is gone, the old data was kept aside,
#    and search finds the test document again (index rebuilt).
set -euo pipefail
cd "$(dirname "$0")"

export COMPOSE_PROJECT_NAME=affine-backup-test
tmp="$(cd "$(mktemp -d)" && pwd -P)"   # -P: Docker on macOS needs the real path
export AFFINE_DATA_DIR="$tmp/data" AFFINE_CONFIG_DIR="$tmp/config" BACKUP_DIR="$tmp/backups"
export AFFINE_PUBLISH_ADDR=127.0.0.1 AFFINE_PORT="${TEST_PORT:-13011}"
export POSTGRES_PASSWORD="$(openssl rand -hex 16)"
url="http://127.0.0.1:$AFFINE_PORT"
mkdir -p "$AFFINE_CONFIG_DIR" "$BACKUP_DIR"
sed "s#http://localhost:3010#$url#" config.example.json > "$AFFINE_CONFIG_DIR/config.json"

email=admin@example.com
password=backup-test-pw-1234
failed=0
pass() { echo "pass $1"; }
fail() { echo "FAIL $1"; failed=1; }

cleanup() {
  docker compose down >/dev/null 2>&1 || true
  # Files written by containers belong to root: delete them from a container.
  docker run --rm -v "$tmp":/t --entrypoint sh pgvector/pgvector:pg16 -c 'rm -rf /t/* /t/.[!.]*' >/dev/null 2>&1 || true
  rm -rf "$tmp" || true
}
trap cleanup EXIT

wait_up() {
  for _ in $(seq 1 100); do
    code=$(curl -s -o /dev/null -w '%{http_code}' "$url/" || true)
    [[ $code =~ ^(200|302)$ ]] && return 0
    sleep 3
  done
  return 1
}
sign_in() {
  curl -s -o /dev/null -w '%{http_code}' -X POST "$url/api/auth/sign-in" \
    -H 'content-type: application/json' -d "{\"email\":\"$email\",\"password\":\"$password\"}"
}
sql() { docker compose exec -T postgres psql -U affine -d affine -Atc "$1"; }
jar="$tmp/cookies"
gql() {
  curl -s -c "$jar" -o /dev/null -X POST "$url/api/auth/sign-in" \
    -H 'content-type: application/json' -d "{\"email\":\"$email\",\"password\":\"$password\"}"
  curl -s -b "$jar" "$url/graphql" "$@"
}
# A workspace with one document that holds the word "zebrafish". The page goes
# straight into the database; the server's auto-indexer finds it from there.
make_document() {
  docker compose cp backup-test-doc.cjs affine:/app/backup-test-doc.cjs >/dev/null 2>&1
  docker compose exec -T affine node /app/backup-test-doc.cjs probe-doc "Indexer probe" \
    "The zebrafish swims in the backup test." > "$tmp/blobs"
  head -1 "$tmp/blobs" | xxd -r -p > "$tmp/root.bin"
  workspace=$(gql -F 'operations={"query":"mutation($init: Upload!){ createWorkspace(init:$init){ id } }","variables":{"init":null}}' \
    -F 'map={"0":["variables.init"]}' -F "0=@$tmp/root.bin;type=application/octet-stream" \
    | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
  [ -n "$workspace" ] || return 1
  sql "insert into snapshots (workspace_id, guid, blob, updated_at)
       values ('$workspace', 'probe-doc', decode('$(sed -n 2p "$tmp/blobs")', 'hex'), now())" >/dev/null
}
# The indexer runs every 30 seconds: wait up to 3 minutes.
search_finds() {
  for _ in $(seq 1 36); do
    gql -H 'content-type: application/json' \
      -d "{\"query\":\"{ workspace(id:\\\"$workspace\\\"){ searchDocs(input:{keyword:\\\"$1\\\"}){ docId } } }\"}" \
      | grep -q probe-doc && return 0
    sleep 5
  done
  return 1
}
storage() { docker compose exec -T affine sh -c "$1"; }

echo "== start"
docker compose up -d >/dev/null 2>&1
wait_up && pass "AFFiNE answers" || { fail "AFFiNE did not start"; docker compose logs --tail 30; exit 1; }

code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$url/api/setup/create-admin-user" \
  -H 'content-type: application/json' -d "{\"email\":\"$email\",\"password\":\"$password\"}")
[ "$code" = 201 ] && pass "admin created" || fail "admin not created ($code)"
signup=$(curl -s -X POST "$url/api/auth/sign-in" -H 'content-type: application/json' \
  -d '{"email":"stranger@example.com","callbackUrl":"/magic-link"}')
[ "$(sql "select count(*) from users where email = 'stranger@example.com'")" = 0 ] && echo "$signup" | grep -qi "sign.\?up" \
  && pass "sign-up of a new account is refused" || fail "sign-up of a new account is not refused"
storage 'echo kept > /root/.affine/storage/backup-test-before.txt'
make_document && pass "test document created" || fail "test document not created"
search_finds zebrafish && pass "search finds the document (indexer)" || fail "search does not find the document"
docker compose run --rm --no-deps -e PGPASSWORD=wrong --entrypoint psql affine-backup -h postgres -U affine -d affine -c 'select 1' >/dev/null 2>&1 \
  && fail "database accepts a wrong password" || pass "database refuses a wrong password"
docker compose run --rm --no-deps -e PGPASSWORD= --entrypoint psql affine-backup -h postgres -U affine -d affine -w -c 'select 1' >/dev/null 2>&1 \
  && fail "database accepts no password" || pass "database refuses a login without password"

echo "== backup"
docker compose run --rm -e BACKUP_ONCE=1 affine-backup
dump=$(ls "$BACKUP_DIR"/affine-*.dump 2>/dev/null | tail -1 || true)
[ -n "$dump" ] && pass "dump written: $(basename "$dump")" || { fail "no dump"; exit 1; }
[ -f "${dump%.dump}.files.tar.gz" ] && pass "file archive written" || fail "no file archive"
tar -tzf "${dump%.dump}.files.tar.gz" | grep -q 'storage/backup-test-before.txt' \
  && pass "archive holds the uploaded file" || fail "archive misses the uploaded file"
tar -tzf "${dump%.dump}.files.tar.gz" | grep -q 'config/config.json' \
  && pass "archive holds config.json" || fail "archive misses config.json"
[ "$(stat -f %u "$dump" 2>/dev/null || stat -c %u "$dump")" = "$(id -u)" ] \
  && pass "backup files belong to this user" || fail "backup files belong to another user"
mode=$(stat -f %Lp "$dump" 2>/dev/null || stat -c %a "$dump")
[ "$mode" = 600 ] && pass "backup files are private (600)" || fail "backup files have mode $mode"
key_before=$(docker compose exec -T affine cat /root/.affine/config/private.key | shasum | cut -c1-16)
[ -n "$key_before" ] && pass "server private key exists" || fail "no server private key"

echo "== change after the backup"
sql "update users set name = 'changed after backup' where email = '$email'" >/dev/null
storage 'echo new > /root/.affine/storage/backup-test-after.txt'

echo "== restore, as on a new server (no private key)"
docker run --rm -v "$AFFINE_CONFIG_DIR":/config --entrypoint rm pgvector/pgvector:pg16 -f /config/private.key
./restore.sh "$dump"
key_after=$(shasum < "$AFFINE_CONFIG_DIR/private.key" 2>/dev/null | cut -c1-16 || true)
[ "$key_after" = "$key_before" ] && pass "private key restored from the backup" || fail "private key not restored"
wait_up && pass "AFFiNE answers after restore" || fail "AFFiNE did not start after restore"
[ "$(sign_in)" = 200 ] && pass "admin signs in after restore" || fail "admin cannot sign in after restore"
[ "$(sql "select count(*) from users where email = '$email' and name is distinct from 'changed after backup'")" = 1 ] \
  && pass "change made after the backup is gone" || fail "change made after the backup is still there"
storage 'cat /root/.affine/storage/backup-test-before.txt' | grep -q kept \
  && pass "uploaded file restored" || fail "uploaded file missing"
storage 'test ! -e /root/.affine/storage/backup-test-after.txt' \
  && pass "file added after the backup is gone" || fail "file added after the backup is still there"
search_finds zebrafish && pass "search index rebuilt after restore" || fail "search finds nothing after restore"
docker compose restart indexer >/dev/null 2>&1
search_finds zebrafish && pass "search index survives an indexer restart" || fail "search index lost at indexer restart"
ls -d "$tmp"/data.before-restore-* >/dev/null 2>&1 \
  && pass "old data kept aside" || fail "old data not kept"
[ -f "$AFFINE_CONFIG_DIR/config.json.from-backup" ] \
  && pass "config.json from the backup kept for comparison" || fail "config.json from the backup missing"

echo "== password reset (no email server)"
old_password="$password"
password=new-test-pw-5678
echo "$password" | ./reset-password.sh "$email" && pass "reset-password.sh ran" || fail "reset-password.sh failed"
[ "$(sign_in)" = 200 ] && pass "admin signs in with the new password" || fail "new password refused"
password="$old_password"
[ "$(sign_in)" = 400 ] && pass "old password no longer works" || fail "old password still works"
echo "short" | ./reset-password.sh "$email" >/dev/null 2>&1 \
  && fail "a 5-character password was accepted" || pass "a too short password is refused"
echo "long-enough-pw" | ./reset-password.sh nobody@example.com >/dev/null 2>&1 \
  && fail "an unknown email was accepted" || pass "an unknown email is refused"

echo
[ "$failed" = 0 ] && echo "all passed" || { echo "some checks failed"; exit 1; }
