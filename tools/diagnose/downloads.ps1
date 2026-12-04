<#
  Read-only diagnostic for "button is grey but updates are waiting" (Windows).
  Run in PowerShell with Steam open (and the debug port on). Prints Steam's download list
  from Steam's own downloads store (no listeners added), and the button's own state.
  Changes nothing.
#>
function Ask($url, $js) {
  $ws = New-Object System.Net.WebSockets.ClientWebSocket
  $ct = [Threading.CancellationToken]::None
  $ws.ConnectAsync([Uri]$url, $ct).Wait()
  $msg = @{ id = 1; method = 'Runtime.evaluate'; params = @{ expression = $js; awaitPromise = $true; returnByValue = $true } } | ConvertTo-Json -Compress -Depth 5
  $bytes = [Text.Encoding]::UTF8.GetBytes($msg)
  $ws.SendAsync([ArraySegment[byte]]$bytes, 'Text', $true, $ct).Wait()
  $buf = New-Object byte[] 4194304
  do {
    $text = ''
    do { $r = $ws.ReceiveAsync([ArraySegment[byte]]$buf, $ct).Result; $text += [Text.Encoding]::UTF8.GetString($buf, 0, $r.Count) } until ($r.EndOfMessage)
    $answer = $text | ConvertFrom-Json
  } until ($answer.id -eq 1)
  $answer.result.result.value
}
$pages = Invoke-RestMethod http://127.0.0.1:8080/json
$shared = ($pages | Where-Object title -eq 'SharedJSContext' | Select-Object -First 1).webSocketDebuggerUrl
$main = ($pages | Where-Object title -eq 'Steam' | Select-Object -First 1).webSocketDebuggerUrl
"STEAM'S DOWNLOADS STORE (what the Downloads page shows):"
Ask $shared 'JSON.stringify({viewing:downloadsStore.CurrentViewingRemoteClientID,all:(downloadsStore.AllTransfers||[]).map(d=>({app:d.appid,done:d.completed,active:d.active,paused:d.paused,queue:d.queue_index,deferred:d.deferred_time})),scheduled:(downloadsStore.ScheduledTransfers||[]).map(d=>d.appid),queued:(downloadsStore.QueuedTransfers||[]).map(d=>d.appid),unqueued:(downloadsStore.UnqueuedTransfers||[]).map(d=>d.appid)})'
"BUTTON:"
Ask $main 'JSON.stringify({version:window.__hkUpdateAll&&window.__hkUpdateAll.v,text:(document.querySelector("#hk-update-all-row button")||{}).textContent,hasOpenerApi:!!(window.opener&&window.opener.SteamClient&&window.opener.SteamClient.Downloads),hasOwnApi:!!(window.SteamClient&&window.SteamClient.Downloads)})'
