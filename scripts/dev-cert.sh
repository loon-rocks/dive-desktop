#!/usr/bin/env bash
set -euo pipefail

name="${GRAPH_DEV_SIGN_IDENTITY:-graph dev}"
keychain="${1:-$HOME/Library/Keychains/login.keychain-db}"

if security find-certificate -c "$name" "$keychain" >/dev/null 2>&1; then
  echo "\"$name\" already exists in $keychain"
  exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
password="$(openssl rand -hex 16)"

openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -subj "/CN=$name" \
  -addext "basicConstraints=critical,CA:false" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning" \
  -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null

legacy=""
if openssl version | grep -q '^OpenSSL 3'; then
  legacy="-legacy"
fi
openssl pkcs12 -export $legacy -inkey "$work/key.pem" -in "$work/cert.pem" \
  -name "$name" -out "$work/identity.p12" -passout "pass:$password"

security import "$work/identity.p12" -k "$keychain" -P "$password" -T /usr/bin/codesign
echo "Created \"$name\" in $keychain. Sign dev builds with it by setting GRAPH_DEV_SIGN_IDENTITY=\"$name\"."
