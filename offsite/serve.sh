#!/bin/sh
# Main server: give the cloud server read-only access to the backup folders.
# One key only (PULL_PUBLIC_KEY), and that key can only run "rsync" in read
# mode below /backups (rrsync -ro). No shell, no forwarding, no writes: the
# folders are also mounted read-only.
set -eu

key="${PULL_PUBLIC_KEY:?set PULL_PUBLIC_KEY in offsite/.env (the cloud server prints it)}"
nl='
'
case "$key" in
  *"$nl"*) echo "serve: PULL_PUBLIC_KEY must be one line" >&2; exit 1 ;;
  "ssh-ed25519 "*) ;;
  *) echo "serve: PULL_PUBLIC_KEY must start with ssh-ed25519" >&2; exit 1 ;;
esac

# The backup files have mode 600: run as the user that owns them.
# SERVE_UID overrides this (Docker Desktop shows every bind mount as root's).
uid="${SERVE_UID:-}"
if [ -z "$uid" ]; then
  for d in /backups/*; do [ -d "$d" ] && uid=$(stat -c %u "$d") && break; done
fi
[ -n "$uid" ] || { echo "serve: no backup folder mounted below /backups" >&2; exit 1; }
[ "$uid" != 0 ] || { echo "serve: the backup folders belong to root; give them to a normal user" >&2; exit 1; }
# The account "backup" with that uid. "*": no password, but not locked
# (sshd refuses locked accounts).
user=backup
grep -q "^$user:" /etc/passwd || {
  echo "$user:x:$uid:$uid:off-site copy:/:/bin/sh" >> /etc/passwd
  echo "$user:*:20000:0:99999:7:::" >> /etc/shadow
}

mkdir -p /keys
[ -f /keys/ssh_host_ed25519_key ] || ssh-keygen -q -t ed25519 -N '' -f /keys/ssh_host_ed25519_key
printf 'restrict,command="/usr/bin/rrsync -ro /backups" %s\n' "$key" > /etc/ssh/pull_authorized_keys
chmod 644 /etc/ssh/pull_authorized_keys

cat > /etc/ssh/sshd_config <<CONF
Port 2222
HostKey /keys/ssh_host_ed25519_key
AuthorizedKeysFile /etc/ssh/pull_authorized_keys
AllowUsers $user
PermitRootLogin no
PasswordAuthentication no
KbdInteractiveAuthentication no
AllowTcpForwarding no
AllowAgentForwarding no
X11Forwarding no
PermitTunnel no
LogLevel VERBOSE
CONF

echo "serve: user $user (uid $uid), folders: $(cd /backups && echo *)"
echo "serve: host key $(ssh-keygen -lf /keys/ssh_host_ed25519_key.pub)"
exec /usr/sbin/sshd -D -e
