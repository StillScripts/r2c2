#!/usr/bin/env bash
# Puts a release live on the production VM (ADR-041). The deploy job unpacks the release
# into /srv/r2c2/releases/<id>, then runs this copy of the script from there, as r2c2.
# Migrates with the new binary, points `current` at it, restarts the app and the queue
# worker, and goes back to the previous release if the app doesn't come up.
set -euo pipefail

root=/srv/r2c2
id=${1:?usage: release.sh <release id>}
release=$root/releases/$id
keep=5

cd "$release"
# The framework reads .env from the working directory, so each release links the shared one.
ln -sfn ../../shared/storage storage
ln -sfn ../../shared/.env .env

./server migrate --force

previous=$(readlink "$root/current" || true)

switch_to() {
  ln -sfn "$1" "$root/current.tmp"
  mv -T "$root/current.tmp" "$root/current"
}

# Must match the line in sudoers exactly, or sudo asks for a password.
restart() {
  sudo /usr/bin/systemctl restart r2c2-server r2c2-queue
}

# SERVER_PORT in .env.
healthy() {
  for _ in $(seq 30); do
    if curl -fs -o /dev/null http://127.0.0.1:8000/up; then
      return 0
    fi
    sleep 1
  done
  return 1
}

switch_to "releases/$id"
restart

if ! healthy; then
  echo "Release $id didn't answer /up within 30 seconds." >&2
  if [ -n "$previous" ]; then
    echo "Going back to $previous. The new migrations stay applied." >&2
    switch_to "$previous"
    restart
  fi
  exit 1
fi

# Keep the newest releases; `current` is always among them.
cd "$root/releases"
# shellcheck disable=SC2012 # release ids are <sha>-<run id>-<attempt>, so ls is safe and sorts by time
ls -1t | tail -n +$((keep + 1)) | while read -r old; do
  rm -rf -- "$old"
done

echo "Release $id is live."
