#!/bin/sh
# Extract a verified set of Debian 13 add-ons. Never install or run maintainer scripts.
set -eu
if [ "$(id -u)" = 0 ] || [ "$#" != 2 ]; then
    echo "Usage as a regular user: sh tests/tcg/stage.sh CACHE NEW_DIRECTORY" >&2
    exit 2
fi
cache=$1
out=$2
manifest=$(dirname "$0")/debian13-amd64.sha256
umask 077
mkdir -- "$out"
while read -r digest path; do
    file=$cache/${path##*/}
    printf '%s  %s\n' "$digest" "$file" | sha256sum -c -
    dpkg-deb -x "$file" "$out"
done < "$manifest"
