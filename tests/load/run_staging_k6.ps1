$ErrorActionPreference = "Continue"
$env:PATH = "C:\laragon\bin\mysql\mysql-8.0.30-winx64\bin;C:\laragon\bin\redis\redis-x64-5.0.14.1;" + $env:PATH
$outDir = "C:\laragon\www\cbt-rust\tests\load\results"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

$stages = @(
    @{ vus = 10;   ramp = "3s";  hold = "12s" },
    @{ vus = 50;   ramp = "4s";  hold = "12s" },
    @{ vus = 100;  ramp = "5s";  hold = "15s" },
    @{ vus = 250;  ramp = "6s";  hold = "15s" },
    @{ vus = 500;  ramp = "8s";  hold = "15s" },
    @{ vus = 1000; ramp = "12s"; hold = "18s" },
    @{ vus = 1500; ramp = "15s"; hold = "20s" },
    @{ vus = 2000; ramp = "20s"; hold = "20s" }
)

$rows = @()

foreach ($st in $stages) {
    $vus = $st.vus
    # Reset staging exam state & login_attempts ONLY in cbt_staging before each stage
    mysql -u root cbt_staging -e "DELETE FROM cbt_siswa WHERE id_jadwal=182; DELETE FROM log_ujian WHERE id_jadwal=182; DELETE FROM login_attempts;"

    $sumPath = "$outDir\stage_${vus}.json"
    $k6Args = @(
        "run",
        "--quiet",
        "-e", "TARGET_URL=http://127.0.0.1:8091",
        "-e", "JADWAL_ID=182",
        "-e", "STAGE_VUS=$vus",
        "-e", "STAGE_RAMP=$($st.ramp)",
        "-e", "STAGE_HOLD=$($st.hold)",
        "--summary-export=$sumPath",
        "C:\laragon\www\cbt-rust\tests\load\k6_cbt_staging.js"
    )

    $proc = Start-Process -FilePath "k6" -ArgumentList $k6Args -NoNewWindow -PassThru
    $cpuSamples = @()
    $ramSamples = @()
    $dbConnSamples = @()
    $redisClientSamples = @()
    $redisMemSamples = @()

    $srvPid = Get-NetTCPConnection -LocalPort 8091 -ErrorAction SilentlyContinue | Select-Object -ExpandProperty OwningProcess -First 1
    $srvProc = if ($srvPid) { Get-Process -Id $srvPid -ErrorAction SilentlyContinue } else { $null }
    $prevCpu = if ($srvProc) { $srvProc.TotalProcessorTime.TotalSeconds } else { 0.0 }
    $prevTime = Get-Date
    $cores = [Environment]::ProcessorCount

    while (-not $proc.HasExited) {
        Start-Sleep -Seconds 1
        $now = Get-Date
        $srvProc = if ($srvPid) { Get-Process -Id $srvPid -ErrorAction SilentlyContinue } else { $null }
        if ($srvProc) {
            $curCpu = $srvProc.TotalProcessorTime.TotalSeconds
            $dt = ($now - $prevTime).TotalSeconds
            if ($dt -gt 0.1) {
                $pct = (($curCpu - $prevCpu) / ($dt * $cores)) * 100.0
                $cpuSamples += [math]::Round([math]::Max(0, $pct), 2)
            }
            $prevCpu = $curCpu
            $prevTime = $now
            $ramSamples += [math]::Round($srvProc.WorkingSet64 / 1MB, 1)
        }
        $tc = (mysql -u root -N -B -e "SHOW GLOBAL STATUS LIKE 'Threads_connected';" 2>$null) -split "`t"
        if ($tc.Count -ge 2) { $dbConnSamples += [int]$tc[1] }

        $rInfo = redis-cli INFO 2>$null
        if ($rInfo) {
            $rc = ($rInfo | Select-String "^connected_clients:(\d+)").Matches.Groups[1].Value
            $rm = ($rInfo | Select-String "^used_memory:(\d+)").Matches.Groups[1].Value
            if ($rc) { $redisClientSamples += [int]$rc }
            if ($rm) { $redisMemSamples += [math]::Round([double]$rm / 1MB, 2) }
        }
    }

    $json = Get-Content $sumPath -Raw | ConvertFrom-Json
    $m = $json.metrics

    $maxCpu = if ($cpuSamples.Count -gt 0) { ($cpuSamples | Measure-Object -Maximum).Maximum } else { 0 }
    $maxRam = if ($ramSamples.Count -gt 0) { ($ramSamples | Measure-Object -Maximum).Maximum } else { 0 }
    $maxDb  = if ($dbConnSamples.Count -gt 0) { ($dbConnSamples | Measure-Object -Maximum).Maximum } else { 0 }
    $maxRc  = if ($redisClientSamples.Count -gt 0) { ($redisClientSamples | Measure-Object -Maximum).Maximum } else { 0 }
    $maxRm  = if ($redisMemSamples.Count -gt 0) { ($redisMemSamples | Measure-Object -Maximum).Maximum } else { 0 }

    $row = [PSCustomObject]@{
        vus = $vus
        reqs = [int]$m.http_reqs.count
        rps = [math]::Round([double]$m.http_reqs.rate, 1)
        err_pct = [math]::Round([double]$m.http_req_failed.value * 100.0, 2)
        p50_ms = [math]::Round([double]$m.http_req_duration.med, 2)
        p90_ms = [math]::Round([double]$m.http_req_duration.'p(90)', 2)
        p95_ms = [math]::Round([double]$m.http_req_duration.'p(95)', 2)
        p99_ms = [math]::Round([double]$m.http_req_duration.'p(99)', 2)
        login_p95_ms      = if ($m.cbt_login_ms)      { [math]::Round([double]$m.cbt_login_ms.'p(95)', 2) } else { 0 }
        dashboard_p95_ms  = if ($m.cbt_dashboard_ms)  { [math]::Round([double]$m.cbt_dashboard_ms.'p(95)', 2) } else { 0 }
        question_p95_ms   = if ($m.cbt_question_ms)   { [math]::Round([double]$m.cbt_question_ms.'p(95)', 2) } else { 0 }
        autosave_p95_ms   = if ($m.cbt_autosave_ms)   { [math]::Round([double]$m.cbt_autosave_ms.'p(95)', 2) } else { 0 }
        submit_p95_ms     = if ($m.cbt_submit_ms)     { [math]::Round([double]$m.cbt_submit_ms.'p(95)', 2) } else { 0 }
        monitoring_p95_ms = if ($m.cbt_monitoring_ms) { [math]::Round([double]$m.cbt_monitoring_ms.'p(95)', 2) } else { 0 }
        cpu_peak_pct    = $maxCpu
        ram_peak_mb     = $maxRam
        db_conn_peak    = $maxDb
        redis_clients   = $maxRc
        redis_mem_mb    = $maxRm
    }
    $rows += $row
    Write-Output ($row | ConvertTo-Json -Compress)
}

$rows | ConvertTo-Json | Out-File -FilePath "$outDir\summary_all_stages.json" -Encoding utf8
Write-Output "ALL STAGES COMPLETE"
