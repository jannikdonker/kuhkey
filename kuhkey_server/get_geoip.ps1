# downloads the current db-ip country db into temp/
# run from the repo root: powershell -ExecutionPolicy Bypass -File kuhkey_server/get_geoip.ps1
$month = Get-Date -Format "yyyy-MM"
$url = "https://download.db-ip.com/free/dbip-country-lite-$month.mmdb.gz"
# full paths, [IO.File] doesn't use the current powershell dir
$dir = Join-Path $PWD "temp"
$gzPath = Join-Path $dir "dbip.mmdb.gz"
$dbPath = Join-Path $dir "dbip-country-lite.mmdb"

New-Item -ItemType Directory -Force $dir | Out-Null
Invoke-WebRequest $url -OutFile $gzPath -UseBasicParsing

# unpack the .gz
$in = [IO.File]::OpenRead($gzPath)
$gz = New-Object IO.Compression.GZipStream($in, [IO.Compression.CompressionMode]::Decompress)
$out = [IO.File]::Create($dbPath)
$gz.CopyTo($out)
$out.Close(); $gz.Close(); $in.Close()
Remove-Item $gzPath

Write-Host "saved $dbPath"
