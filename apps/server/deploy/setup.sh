#!/usr/bin/env bash
# Sets up the production VM (Ubuntu 24.04, Lightsail) for the Laravel server (ADR-041).
# Copy this folder to the VM and run it as root; it's safe to run again:
#
#   sudo ./deploy/setup.sh [deploy-key.pub]
#
# The optional public key is the one GitHub Actions deploys with; it's added for r2c2.
# Secrets aren't written here. The script lists the files still missing and stops before
# starting anything that needs them, so run it again once they're in place.
set -euo pipefail

litestream_version=0.5.19

here=$(cd "$(dirname "$0")" && pwd)
root=/srv/r2c2
database=$root/shared/storage/app/database.sqlite

if [ "$(id -u)" -ne 0 ]; then
  echo "Run as root: sudo $0" >&2
  exit 1
fi

arch=$(dpkg --print-architecture)

echo "Packages"
export DEBIAN_FRONTEND=noninteractive
if [ ! -f /usr/share/keyrings/cloudflare-main.gpg ]; then
  curl -fsSL https://pkg.cloudflare.com/cloudflare-main.gpg -o /usr/share/keyrings/cloudflare-main.gpg
  echo "deb [signed-by=/usr/share/keyrings/cloudflare-main.gpg] https://pkg.cloudflare.com/cloudflared any main" \
    >/etc/apt/sources.list.d/cloudflared.list
fi
if [ ! -f /usr/share/keyrings/caddy-stable-archive-keyring.gpg ]; then
  curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/gpg.key |
    gpg --dearmor -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
  curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt \
    -o /etc/apt/sources.list.d/caddy-stable.list
fi
apt-get update -q
# A new instance starts from the blueprint's image, so bring it up to date first.
# unattended-upgrades then keeps security updates coming.
apt-get full-upgrade -yq -o Dpkg::Options::=--force-confold
apt-get install -yq curl sqlite3 unattended-upgrades cloudflared caddy

if [ "$(litestream version 2>/dev/null || true)" != "$litestream_version" ]; then
  # Litestream names the x86 build x86_64, where Debian says amd64.
  [ "$arch" = amd64 ] && litestream_arch=x86_64 || litestream_arch=$arch
  deb=$(mktemp --suffix=.deb)
  curl -fsSL -o "$deb" \
    "https://github.com/benbjohnson/litestream/releases/download/v$litestream_version/litestream-$litestream_version-linux-$litestream_arch.deb"
  dpkg -i "$deb"
  rm -f "$deb"
fi

echo "User and folders"
if ! id r2c2 >/dev/null 2>&1; then
  useradd --system --create-home --shell /bin/bash r2c2
fi
install -d -o r2c2 -g r2c2 -m 755 "$root" "$root/releases" "$root/shared"
install -d -o r2c2 -g r2c2 -m 750 "$root/shared/storage" "$root/shared/storage/app" "$root/shared/storage/logs"

if [ -n "${1:-}" ]; then
  install -d -o r2c2 -g r2c2 -m 700 /home/r2c2/.ssh
  touch /home/r2c2/.ssh/authorized_keys
  if ! grep -qxF "$(cat "$1")" /home/r2c2/.ssh/authorized_keys; then
    cat "$1" >>/home/r2c2/.ssh/authorized_keys
  fi
  chown r2c2:r2c2 /home/r2c2/.ssh/authorized_keys
  chmod 600 /home/r2c2/.ssh/authorized_keys
fi

echo "SSH: keys only"
cat >/etc/ssh/sshd_config.d/50-r2c2.conf <<'EOF'
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
EOF
systemctl reload ssh

echo "sudoers, units and Litestream config"
install -m 440 "$here/sudoers" /etc/sudoers.d/r2c2
visudo -cf /etc/sudoers.d/r2c2 >/dev/null
install -m 644 "$here"/systemd/* /etc/systemd/system/
install -m 644 "$here/litestream.yml" /etc/litestream.yml
systemctl daemon-reload
systemctl enable r2c2-server r2c2-queue r2c2-schedule.timer litestream >/dev/null

missing=()
[ -f "$root/shared/.env" ] || missing+=("$root/shared/.env (from env.production.example, owned by r2c2, mode 600)")
[ -f /etc/litestream.env ] || missing+=("/etc/litestream.env (LITESTREAM_ACCESS_KEY_ID, LITESTREAM_SECRET_ACCESS_KEY, R2_BACKUP_ENDPOINT; root:r2c2, mode 640)")
[ -f /etc/cloudflared/tunnel-token ] || missing+=("/etc/cloudflared/tunnel-token (the tunnel's token; mode 600)")
if [ ${#missing[@]} -gt 0 ]; then
  echo
  echo "Set up so far. Add these, then run this script again:"
  printf '  - %s\n' "${missing[@]}"
  exit 1
fi

echo "Database"
if [ ! -f "$database" ]; then
  # A rebuilt VM gets its data back from R2; a new one starts empty, in WAL mode.
  runuser -u r2c2 -- bash -c "set -a; . /etc/litestream.env; litestream restore -config /etc/litestream.yml -if-replica-exists '$database'"
  if [ -f "$database" ]; then
    echo "Restored the database from R2."
  else
    runuser -u r2c2 -- sqlite3 "$database" 'pragma journal_mode = wal;' >/dev/null
    echo "No replica in R2 yet, so started an empty database."
  fi
fi
systemctl restart litestream

echo "Tunnel"
if ! systemctl is-enabled --quiet cloudflared 2>/dev/null; then
  cloudflared service install "$(cat /etc/cloudflared/tunnel-token)"
fi

echo "Root domains"
# Caddy redirects root client domains (ADR-045). Lightsail's own firewall has to allow 80 and
# 443 too (docs/deploy.md step 13).
install -m 644 "$here/Caddyfile" /etc/caddy/Caddyfile
caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile >/dev/null
systemctl enable caddy >/dev/null
systemctl reload-or-restart caddy
if ufw status | grep -q "Status: active"; then
  ufw allow 80/tcp >/dev/null
  ufw allow 443/tcp >/dev/null
fi

echo "Timer"
systemctl start r2c2-schedule.timer

echo
if [ -L "$root/current" ]; then
  systemctl restart r2c2-server r2c2-queue
  echo "Done. The app and the queue worker restarted on $(readlink "$root/current")."
else
  echo "Done. Run Deploy in GitHub Actions to put the first release live."
fi
if [ -f /var/run/reboot-required ]; then
  echo "Updates need a restart: sudo reboot. Everything starts again on boot."
fi
