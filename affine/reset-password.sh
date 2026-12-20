#!/bin/bash
# Set a new password for an AFFiNE account, with no email server.
#
#   affine/reset-password.sh you@example.com
#
# It asks for the new password twice. With no terminal, it reads one line
# from standard input. AFFiNE's own library (@node-rs/argon2, in the server
# container) hashes it, and the hash goes into the database. The password is
# never on a command line. Sessions that are signed in stay signed in.
set -euo pipefail
cd "$(dirname "$0")"

email="${1:?usage: reset-password.sh <email>}"
if [ -t 0 ]; then
  read -rsp "New password for $email: " password; echo
  read -rsp "Again: " again; echo
  [ "$password" = "$again" ] || { echo "reset-password: the two passwords differ" >&2; exit 1; }
else
  IFS= read -r password
fi
# AFFiNE's default password rule (auth.passwordRequirements): 8 to 32 characters.
if [ "${#password}" -lt 8 ] || [ "${#password}" -gt 32 ]; then
  echo "reset-password: use 8 to 32 characters" >&2; exit 1
fi

hash="$(printf '%s' "$password" | docker compose exec -T affine node -e '
  const { hash } = require("@node-rs/argon2");
  let s = "";
  process.stdin.on("data", (d) => (s += d)).on("end", async () => process.stdout.write(await hash(s)));
')"
case "$hash" in
  '$argon2'*) ;;
  *) echo "reset-password: could not make the password hash" >&2; exit 1 ;;
esac

updated="$(docker compose exec -T postgres psql -U affine -d affine -Atq -v ON_ERROR_STOP=1 \
  -v email="$email" -v hash="$hash" <<'SQL'
update users set password = :'hash' where email = :'email' returning email;
SQL
)"
[ -n "$updated" ] || { echo "reset-password: no account with the email $email" >&2; exit 1; }
echo "reset-password: new password set for $email"
