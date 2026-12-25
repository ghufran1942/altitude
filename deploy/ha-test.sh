#!/bin/bash
# Failover rehearsal on one machine. Starts a "main" stack and a "cloud"
# standby stack, checks replication, read-only mode and backups, then stops
# main, promotes the standby and checks that it takes writes. Removes
# everything at the end. Needs Docker, curl and python3.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# Real path: on macOS /var is a symlink, and Docker Desktop does not follow it for bind mounts.
tmp="$(cd "$(mktemp -d)" && pwd -P)"
main_http=18091 cloud_http=18092 db_port=55441
failed=0

pass() { echo "pass $1"; }
fail() { echo "FAIL $1"; failed=$((failed + 1)); }
check() { if [ "$2" = "$3" ]; then pass "$1"; else fail "$1: got '$2', want '$3'"; fi; }
json() { python3 -c "import sys,json; d=json.load(sys.stdin); print($1)"; }
api() { # api <port> <method> <path> [token] [body] -> prints "<status> <body>"
  local args=(-s -o "$tmp/body" -w '%{http_code}' -X "$2" "http://127.0.0.1:$1$3")
  [ -n "${4:-}" ] && args+=(-H "Authorization: Bearer $4")
  [ -n "${5:-}" ] && args+=(-H 'Content-Type: application/json' -d "$5")
  local code; code=$(curl "${args[@]}"); echo "$code $(cat "$tmp/body")"
}
status() { cut -d' ' -f1 <<<"$1"; }
body() { cut -d' ' -f2- <<<"$1"; }

# Shared secrets, as the real setup copies them from main to cloud.
cat > "$tmp/main.env" <<ENV
POSTGRES_PASSWORD=$(openssl rand -hex 16)
JWT_SECRET=$(openssl rand -hex 32)
REPLICATION_PASSWORD=$(openssl rand -hex 16)
ENV
cp "$tmp/main.env" "$tmp/cloud.env"
# Test only: allow replication from any address, and publish the main
# database where the cloud containers can reach it through the host.
bind=0.0.0.0; [ "$(uname)" = Darwin ] && bind=127.0.0.1
cat >> "$tmp/main.env" <<ENV
REPLICATION_CIDR=0.0.0.0/0
DB_PUBLISH_ADDR=$bind
DB_PUBLISH_PORT=$db_port
HTTP_PUBLISH_ADDR=127.0.0.1
HTTP_PORT=$main_http
ALLOW_SIGNUP=true
BACKUP_DIR=$tmp/main-backups
TAG=hatest
ENV
cat >> "$tmp/cloud.env" <<ENV
PRIMARY_HOST=host.docker.internal
PRIMARY_PORT=$db_port
DB_PUBLISH_ADDR=127.0.0.1
DB_PUBLISH_PORT=$((db_port + 1))
HTTP_PUBLISH_ADDR=127.0.0.1
HTTP_PORT=$cloud_http
BACKUP_DIR=$tmp/cloud-backups
TAG=hatest
ENV

# Made here, so they belong to this user and not to root.
mkdir -p "$tmp/main-backups" "$tmp/cloud-backups"

main() { docker compose --progress quiet -p altitude-hatest-main -f "$here/compose.yml" --env-file "$tmp/main.env" "$@"; }
cloud() { docker compose --progress quiet -p altitude-hatest-cloud -f "$here/compose.standby.yml" --env-file "$tmp/cloud.env" "$@"; }
cleanup() {
  cloud down -v --remove-orphans >/dev/null 2>&1 || true
  main down -v --remove-orphans >/dev/null 2>&1 || true
  rm -rf "$tmp" || true
}
trap cleanup EXIT

echo "== start main"
main up -d --build --wait
r=$(api $main_http POST /api/auth/signup "" '{"email":"ha@example.com","password":"ha-password"}')
check "signup on main" "$(status "$r")" 201
token=$(body "$r" | json 'd["access_token"]')
check "save v1 on main" "$(status "$(api $main_http PUT /api/state "$token" '{"data":{"v":1},"writer_id":"t"}')")" 200

echo "== start cloud standby"
cloud up -d --build --wait
for _ in $(seq 1 30); do
  state=$(main exec -T db psql -U altitude -d altitude -tAc "select state from pg_stat_replication limit 1")
  [ "$state" = streaming ] && break; sleep 1
done
check "main streams to the standby" "$state" streaming
check "standby reports its role" "$(curl -s 127.0.0.1:$cloud_http/readyz | json 'd["role"]')" standby

r=$(api $cloud_http GET /api/state "$token")
check "standby serves replicated data with main's token" "$(body "$r" | json 'd["data"]["v"]')" 1
check "standby refuses writes" "$(status "$(api $cloud_http PUT /api/state "$token" '{"data":{"v":9}}')")" 503

api $main_http PUT /api/state "$token" '{"data":{"v":2},"writer_id":"t"}' >/dev/null
v=0; for _ in $(seq 1 20); do
  v=$(body "$(api $cloud_http GET /api/state "$token")" | json 'd["data"]["v"]'); [ "$v" = 2 ] && break; sleep 0.5
done
check "new write on main reaches the standby" "$v" 2

echo "== backups"
dump=""; for _ in $(seq 1 30); do dump=$(ls "$tmp"/cloud-backups/altitude-*.dump 2>/dev/null | head -1 || true); [ -n "$dump" ] && break; sleep 1; done
if [ -n "$dump" ]; then
  pass "standby wrote a backup: $(basename "$dump")"
  n=$(cloud exec -T backup pg_restore --list "/backups/$(basename "$dump")" | grep -c "TABLE DATA public" || true)
  want=$(main exec -T db psql -U altitude -d altitude -tAc "select count(*) from information_schema.tables where table_schema = 'public' and table_type = 'BASE TABLE'" || true)
  # An empty or zero count must fail, not match an empty backup.
  [ "${want:-0}" -gt 0 ] || want="a table count above 0 on main"
  check "backup holds every table of main" "$n" "$want"
else
  fail "standby wrote no backup"
fi
[ -n "$(ls "$tmp"/main-backups/altitude-*.dump 2>/dev/null || true)" ] && pass "main wrote a backup" || fail "main wrote no backup"

echo "== failover: main goes down"
main stop >/dev/null
"$here/promote.sh" --env-file "$tmp/cloud.env" -p altitude-hatest-cloud
check "cloud is now primary" "$(curl -s 127.0.0.1:$cloud_http/readyz | json 'd["role"]')" primary
check "old token still works on cloud" "$(body "$(api $cloud_http GET /api/state "$token")" | json 'd["data"]["v"]')" 2
r=$(api $cloud_http POST /api/auth/login "" '{"email":"ha@example.com","password":"ha-password"}')
check "sign-in works on cloud" "$(status "$r")" 200
token2=$(body "$r" | json 'd["access_token"]')
check "cloud takes writes" "$(status "$(api $cloud_http PUT /api/state "$token2" '{"data":{"v":3},"writer_id":"t"}')")" 200
check "write is stored" "$(body "$(api $cloud_http GET /api/state "$token2")" | json 'd["data"]["v"]')" 3
"$here/promote.sh" --env-file "$tmp/cloud.env" -p altitude-hatest-cloud | grep -q "already a primary" \
  && pass "promote twice is harmless" || fail "promote twice"

echo
[ "$failed" = 0 ] && echo "all passed" || { echo "$failed failed"; exit 1; }
