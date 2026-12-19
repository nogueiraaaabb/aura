$Path = 'C:\Users\jgytn\Downloads\AURA-v1.1.1-NVIDIA-windows\AURA\tools\aura-settings-ui\aura-settings-ui.ps1'
$c = Get-Content -Path $Path -Raw
$c = $c -replace 'New-Object System\.Drawing\.Point\(', '[System.Drawing.Point]::new('
$c = $c -replace 'New-Object System\.Drawing\.Size\(', '[System.Drawing.Size]::new('
$c = $c -replace 'New-Object System\.Drawing\.Rectangle\(', '[System.Drawing.Rectangle]::new('
Set-Content -Path $Path -Value $c -Encoding UTF8
Write-Host 'Fixed'
