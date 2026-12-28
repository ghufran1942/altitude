#!/bin/bash
# Test of run.sh with a stub docker and a stub sleep. No container is used.
# Requirements R-203 to R-207 (D-60, A101).
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"

cat > "$tmp/bin/docker" <<'STUB'
#!/bin/bash
# The state of "altitude-sandbox" is in files under $STUB. Two stopped containers
# with similar names are in the list too, for a name filter that is too wide.
# Its ID is abc123; a container that takes its place has the ID def456.
s="$STUB" state="$(cat "$STUB/state")" mode="$(cat "$STUB/mode")" id="$(cat "$STUB/id")"
case "$1" in container|image|buildx) shift ;; esac
echo "$*" >> "$s/calls"
cmd="$1"; shift
die() { echo "$2" >&2; exit "$1"; }
missing="Error response from daemon: No such container:"
conflict='docker: Error response from daemon: Conflict. The container name "/altitude-sandbox" is already in use by container "'"$id"'".'
fmt='' all='' quiet='' force='' want='' name=. target='' c=altitude-sandbox args="$*"
while [ $# -gt 0 ]; do
  case "$1" in
    --format=*) fmt="${1#*=}" ;;
    --format) fmt="$2"; shift ;;
    -f|--filter) case "${2:-}" in
        name=*) name="${2#name=}" ;; status=*) want="${2#status=}" all=1 ;;
        *'{{'*) fmt="$2" ;; *) force=1; shift; continue ;;
      esac; shift ;;
    --force) force=1 ;;
    -a|--all) all=1 ;;
    -q|--quiet) quiet=1 ;;
    -aq|-qa) all=1 quiet=1 ;;
    *) target="$1" ;;
  esac
  shift
done
show() {
  local t="$1" running=false status=Exited
  [ "$state" = running ] && running=true status=Up
  t="${t//'{{.State.Running}}'/$running}"; t="${t//'{{.State.Status}}'/$state}"
  t="${t//'{{.State}}'/$state}"; t="${t//'{{.Status}}'/$status}"
  t="${t//'{{.Names}}'/$c}"; t="${t//'{{.Name}}'//$c}"
  t="${t//'{{.ID}}'/$id}"; t="${t//'{{.Id}}'/$id}"
  case "$t" in *'{{'*) die 64 "stub docker: unsupported format $1" ;; esac
  echo "$t"
}
[ "$mode" != warning ] || echo "WARNING: Error parsing config file" >&2 # The call itself succeeds.
if [ "$mode" = daemon-down ]; then
  case "$cmd" in exec|inspect|ps|ls|list|info|version)
    die 1 "Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?" ;;
  esac
fi
case "$cmd" in
  info|version) ;;
  build) [ "$mode" != build-fail ] || die 1 "ERROR: failed to solve: build failed"; echo sha256:abc ;;
  inspect)
    [ "$target" = altitude-sandbox ] || [ "$target" = "$id" ] || state=none
    [ "$state" != none ] || die 1 "$missing altitude-sandbox"
    [ -n "$fmt" ] || fmt='[{"Id": "{{.Id}}", "State": {"Status": "{{.State}}", "Running": {{.State.Running}}}}]'
    show "$fmt" ;;
  ps|ls|list)
    [ "$mode" != ps-late ] || state=running # docker ps can be behind the real state.
    [ -n "$fmt" ] || fmt='{{.ID}} {{.Status}} {{.Names}}'
    for c in altitude-sandbox altitude-sandbox-2 my-altitude-sandbox; do
      [ "$c" = altitude-sandbox ] || state=exited id="similar-$c"
      [ "$state" != none ] || continue
      [[ "$c" =~ $name || "/$c" =~ $name ]] || continue # As docker does.
      [ -n "$all" ] || [ "$state" = running ] || continue
      [ -z "$want" ] || [ "$want" = "$state" ] || continue
      if [ -n "$quiet" ]; then echo "$id"; else show "$fmt"; fi
    done ;;
  exec)
    [ "$state" != none ] || die 1 "$missing altitude-sandbox"
    n="$(cat "$s/fails")"
    if [ "$mode" = rm-created ]; then # The container starts after the failing tries.
      if [ "$n" -eq 0 ]; then state=running; echo running > "$s/state"; else echo $((n - 1)) > "$s/fails"; fi
    fi
    [ "$state" = running ] || die 1 "Error response from daemon: container $id is not running"
    case "$args" in *"altitude-sandbox pg_isready "*) ;; *) die 64 "stub docker: unsupported exec $args" ;; esac
    [ "$n" -eq 0 ] || { echo $((n - 1)) > "$s/fails"; exit 2; } ;;
  rm)
    # What another process does between the state query and this call.
    case "$mode" in
      rm-denied) die 1 "Error response from daemon: permission denied" ;;
      rm-gone) state=none ;;
      rm-replaced) state=running id=def456 ;;
      rm-created) state=created id=def456 ;;
      rm-removing) echo removing > "$s/state"; die 1 "Error response from daemon: removal of container $target is already in progress" ;;
      rm-started) state=running ;;
    esac
    echo "$state" > "$s/state"; echo "$id" > "$s/id"
    [ "$target" = altitude-sandbox ] || [ "$target" = "$id" ] || state=none
    if [ "$state" = none ]; then [ -n "$force" ] || die 1 "$missing $target"; echo "$missing $target" >&2; exit 0; fi
    if [ "$state" = running ]; then
      [ -n "$force" ] || die 1 "Error response from daemon: cannot remove container \"$target\": container is running: stop the container before removing or force remove"
      touch "$s/removed_running"
    fi
    [ "$id" = abc123 ] || touch "$s/removed_other"
    echo none > "$s/state" ;;
  run)
    case "$mode" in
      rm-removing) state=none ;; # The other removal has ended.
      run-conflict) echo running > "$s/state"; die 125 "$conflict" ;;
      # Another process removes the new container before its start, and creates the next.
      run-marked) echo running > "$s/state"; die 125 "docker: Error response from daemon: container is marked for removal and cannot be started" ;;
      run-gone) echo running > "$s/state"; die 125 "docker: $missing def456" ;;
      port) echo created > "$s/state"; die 125 "docker: Error response from daemon: Bind for 127.0.0.1:55432 failed: port is already allocated." ;;
    esac
    [ "$state" = none ] || die 125 "$conflict"
    echo running > "$s/state"; cp "$s/new_fails" "$s/fails"; echo def456 > "$s/id"; echo def456 ;;
  logs) [ "$state" != none ] || die 1 "$missing altitude-sandbox"; echo "LOG: database system is starting up" ;;
  *) die 64 "stub docker: unsupported command $cmd" ;;
esac
STUB
# Records each wait and returns at once. Ends a loop that does not stop.
cat > "$tmp/bin/sleep" <<'STUB'
#!/bin/bash
echo "$*" >> "$STUB/sleeps"
[ "$(wc -l < "$STUB/sleeps")" -lt 100 ]
STUB
chmod +x "$tmp/bin/docker" "$tmp/bin/sleep"

# A docker called by another path finds no daemon, so the real one is never used.
export PATH="$tmp/bin:$PATH" STUB="$tmp/case" DOCKER_HOST="unix://$tmp/no-daemon.sock" DOCKER_CONFIG="$tmp"
unset DOCKER_CONTEXT BASH_ENV

failed=0 test=''
ready="ready: postgres://altitude:altitude@localhost:55432/altitude"
# run NAME STATE FAILS MODE [run.sh argument]. FAILS: failing pg_isready calls.
run() {
  test="$1"; rm -rf "$STUB"; mkdir "$STUB"
  echo "$2" > "$STUB/state"; echo "$3" > "$STUB/fails"; echo "$4" > "$STUB/mode"; echo abc123 > "$STUB/id"
  echo "${new_fails:-0}" > "$STUB/new_fails"; : > "$STUB/calls"; : > "$STUB/sleeps"
  shift 4
  "$here/run.sh" "$@" > "$STUB/out" 2> "$STUB/err"; status=$?
  echo "-- $test"
}
eq() { [ "$2" = "$3" ] || { echo "FAIL $test: $1: expected '$3', got '$2'"; failed=1; }; }
has() { grep -qF -- "$2" "$STUB/$1" || { echo "FAIL $test: std$1 lacks '$2'"; failed=1; }; }
count() { grep -c "^$1 " "$STUB/calls"; }
tries() { grep -c '^exec .*pg_isready' "$STUB/calls"; }
# The build, rm and run calls, in order.
changes() { awk '$1 ~ /^(build|rm|run)$/ { printf "%s ", $1 }' "$STUB/calls"; }
waits() { wc -l < "$STUB/sleeps" | tr -d ' '; }
state() { cat "$STUB/state"; }
kept() { eq "running container removed" "$([ -e "$STUB/removed_running" ] && echo yes || echo no)" no
  eq "container of another process removed" "$([ -e "$STUB/removed_other" ] && echo yes || echo no)" no; }
ok() { eq status "$status" 0; eq stdout "$(cat "$STUB/out")" "$ready"; }
one_second() { eq "waits that are not 1 s" "$(grep -cvx 1 "$STUB/sleeps")" 0; }

run "R-203 running, ready at once" running 0 none
ok; eq changes "$(changes)" ""; eq waits "$(waits)" 0
run "R-203 running, ready after 3 failures" running 3 none
ok; eq changes "$(changes)" ""; eq tries "$(tries)" 4; one_second
eq "waited at least twice" "$(($(waits) >= 2))" 1
run "R-203 R-204 ready on try 30" running 29 none
ok; eq changes "$(changes)" ""; eq tries "$(tries)" 30

run "R-204 running, never ready" running 999 none
eq status "$status" 1; eq tries "$(tries)" 30; eq changes "$(changes)" ""; eq state "$(state)" running
has err "LOG: database system is starting up"; eq stdout "$(cat "$STUB/out")" ""; one_second
eq "29 or 30 waits" "$(($(waits) >= 29 && $(waits) <= 30))" 1
new_fails=999 run "R-204 new container, never ready" none 0 none
eq status "$status" 1; eq changes "$(changes)" "build run "; eq state "$(state)" running
eq "tries after run" "$(sed -n '/^run /,$p' "$STUB/calls" | grep -c pg_isready)" 30
has err "LOG: database system is starting up"

for s in exited created; do
  run "R-205 container $s" "$s" 0 none
  ok; eq changes "$(changes)" "build rm run "
done
run "R-205 container has just stopped, docker ps still shows it as running" exited 0 ps-late
ok; eq changes "$(changes)" "build rm run "
new_fails=2 run "R-205 no container" none 0 none
ok; eq changes "$(changes)" "build run "; eq tries "$(sed -n '/^run /,$p' "$STUB/calls" | grep -c pg_isready)" 3
eq "run names the container" "$(grep -c '^run .*--name altitude-sandbox ' "$STUB/calls")" 1
run "R-205 --fresh, running and ready" running 0 none --fresh
ok; eq changes "$(changes)" "build rm run "
run "R-205 --fresh, running and not ready" running 999 none --fresh
ok; eq changes "$(changes)" "build rm run "; eq waits "$(waits)" 0
run "R-205 --fresh, stopped" exited 0 none --fresh
ok; eq changes "$(changes)" "build rm run "
run "R-205 --fresh, no container" none 0 none --fresh
ok; eq runs "$(count run)" 1

run "R-203 running, docker prints a warning" running 0 warning
ok; eq changes "$(changes)" ""
for s in running exited; do
  run "R-205 --fresh, container $s, docker prints a warning" "$s" 0 warning --fresh
  ok; eq changes "$(changes)" "build rm run "; eq "ID of the container" "$(cat "$STUB/id")" def456
done
run "R-205 stopped, docker prints a warning" exited 0 warning
ok; eq changes "$(changes)" "build rm run "; eq "ID of the container" "$(cat "$STUB/id")" def456
run "R-205 no container, docker prints a warning" none 0 warning
ok; eq changes "$(changes)" "build run "

run "R-206 another process creates the container first" none 3 run-conflict
ok; eq changes "$(changes)" "build run "; eq tries "$(sed -n '/^run /,$p' "$STUB/calls" | grep -c pg_isready)" 4; kept
run "R-206 container starts before the remove" exited 3 rm-started
ok; eq removes "$(count rm)" 1; kept
run "R-206 container is gone at the remove, another one runs" exited 3 rm-replaced
ok; eq removes "$(count rm)" 1; kept
run "R-206 container is gone at the remove, another one is created and starts later" exited 3 rm-created
ok; eq changes "$(changes)" "build rm run "; eq tries "$(tries)" 4; one_second; eq state "$(state)" running; kept
run "R-206 --fresh, container is replaced before the remove" running 3 rm-replaced --fresh
ok; eq changes "$(changes)" "build rm run "; eq tries "$(tries)" 4; kept
run "R-206 --fresh, another process has created a container and not yet started it" exited 3 rm-created --fresh
ok; eq changes "$(changes)" "build rm run "; eq tries "$(tries)" 4; kept
for m in run-marked run-gone; do
  run "R-206 another process removes the new container before its start ($m)" none 3 "$m"
  ok; eq changes "$(changes)" "build run "; eq tries "$(tries)" 4; kept
done
new_fails=3 run "R-206 container is gone at the remove" exited 0 rm-gone
ok; eq changes "$(changes)" "build rm run "; eq tries "$(tries)" 4; kept
new_fails=3 run "R-206 another process is removing the container" exited 0 rm-removing
ok; eq changes "$(changes)" "build rm run "; eq tries "$(tries)" 4; kept

run "R-207 state query fails" running 0 daemon-down
eq status "$status" 1; has err "Cannot connect to the Docker daemon"
eq removes "$(count rm)" 0; eq runs "$(count run)" 0
run "R-207 build fails" none 0 build-fail
eq status "$status" 1; has err "failed to solve: build failed"; eq changes "$(changes)" "build "
for s in exited created; do
  run "R-207 remove fails, container $s" "$s" 0 rm-denied
  eq status "$status" 1; has err "permission denied"; eq changes "$(changes)" "build rm "
done
for s in running exited; do
  run "R-205 R-207 --fresh remove fails, container $s" "$s" 0 rm-denied --fresh
  eq status "$status" 1; has err "permission denied"; eq changes "$(changes)" "build rm "
  eq stdout "$(cat "$STUB/out")" ""; eq state "$(state)" "$s"
done
run "R-207 run fails, port in use" none 0 port
eq status "$status" 1; has err "port is already allocated"; eq changes "$(changes)" "build run "
eq tries "$(sed -n '/^run /,$p' "$STUB/calls" | grep -c pg_isready)" 0

[ "$failed" -eq 0 ] && echo "pass run-test.sh"
exit "$failed"
