#!/bin/sh
# downloads the current db-ip country db into temp/
# run from the repo root: sh kuhkey_server/get_geoip.sh
set -e
mkdir -p temp
curl -fsSL "https://download.db-ip.com/free/dbip-country-lite-$(date +%Y-%m).mmdb.gz" \
  | gunzip > temp/dbip-country-lite.mmdb
echo "saved temp/dbip-country-lite.mmdb"
