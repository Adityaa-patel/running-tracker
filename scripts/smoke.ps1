param(
    [string]$BaseUrl = "http://localhost:8080",
    [string]$Username = "lena",
    [string]$Password = "veloce-demo"
)

$ErrorActionPreference = "Stop"
$session = New-Object Microsoft.PowerShell.Commands.WebRequestSession

function Step($name) {
    Write-Host "→ $name"
}

Step "health"
$health = Invoke-RestMethod -Uri "$BaseUrl/healthz" -WebSession $session
if ($health.status -ne "ok") { throw "health check failed" }

Step "login"
$body = @{ identifier = $Username; password = $Password } | ConvertTo-Json
$auth = Invoke-RestMethod -Method Post -Uri "$BaseUrl/api/v1/auth/login" `
    -ContentType "application/json" -Body $body -WebSession $session
$headers = @{ Authorization = "Bearer $($auth.access_token)" }

Step "feed"
$feed = Invoke-RestMethod -Uri "$BaseUrl/api/v1/feed?limit=5" -Headers $headers -WebSession $session
if ($null -eq $feed.items) { throw "feed response is missing items" }

Step "goals"
$goals = Invoke-RestMethod -Uri "$BaseUrl/api/v1/goals" -Headers $headers -WebSession $session
$goalBody = @{
    title = "Smoke test distance"
    metric = "distance_meters"
    period = "week"
    sport_type = "run"
    target_value = 5000
} | ConvertTo-Json
$goal = Invoke-RestMethod -Method Post -Uri "$BaseUrl/api/v1/goals" `
    -ContentType "application/json" -Body $goalBody -Headers $headers -WebSession $session
if (-not $goal.id) { throw "goal creation returned no id" }
Invoke-RestMethod -Method Delete -Uri "$BaseUrl/api/v1/goals/$($goal.id)" -Headers $headers -WebSession $session | Out-Null

Step "notifications"
$notifications = Invoke-RestMethod -Uri "$BaseUrl/api/v1/notifications?limit=5" -Headers $headers -WebSession $session
if ($null -eq $notifications.unread) { throw "notifications response is missing unread count" }

Step "athlete search"
$search = Invoke-RestMethod -Uri "$BaseUrl/api/v1/athletes?q=le" -Headers $headers -WebSession $session
if ($null -eq $search) { throw "athlete search returned null" }

if ($feed.items.Count -gt 0) {
    Step "activity detail"
    $activity = Invoke-RestMethod -Uri "$BaseUrl/api/v1/activities/$($feed.items[0].id)" `
        -Headers $headers -WebSession $session
    if ($null -eq $activity.streams) { throw "activity detail is missing streams" }
}

Write-Host ""
Write-Host "Veloce smoke test passed for $Username on $BaseUrl" -ForegroundColor Green
