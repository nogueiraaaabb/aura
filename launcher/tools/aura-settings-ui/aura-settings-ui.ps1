# =============================================================================
# AURA Settings Manager - Lightweight standalone WinForms UI
# Manages data\7952987A\settings.ini with timestamped backups,
# preserves comments/formatting/unknown keys, shows LARP_* env overrides,
# includes GTX 1660 Ti Safe preset + Launch Aura Launcher button.
# =============================================================================

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

# --- Paths ---
$ScriptDir   = Split-Path -Parent $PSCommandPath
$AuraRoot    = Split-Path -Parent $ScriptDir
$SettingsIni = Join-Path $AuraRoot 'data\7952987A\settings.ini'
$AuraCmd     = Join-Path $AuraRoot 'aura.cmd'
$BackupDir   = Join-Path $AuraRoot 'tools\aura-settings-ui\backups'

if (!(Test-Path $BackupDir)) { New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null }

# =============================================================================
# INI parsing helpers (preserve comments, blank lines, sections, unknown keys)
# =============================================================================
function Get-IniLines {
    param([string]$Path)
    if (!(Test-Path $Path)) { return @() }
    $lines = @()
    Get-Content -Path $Path | ForEach-Object { $lines += $_ }
    return $lines
}

function Set-IniValue {
    param([string]$Path, [string]$Key, [string]$Value)
    if (!(Test-Path $Path)) { Set-Content -Path $Path -Value '' }
    $lines = Get-IniLines -Path $Path
    $found   = $false
    $keyLower = $Key.ToLower()
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $trimmed = $lines[$i].Trim()
        if ($trimmed -eq '' -or $trimmed.StartsWith(';') -or $trimmed.StartsWith('#') -or $trimmed.StartsWith('[')) { continue }
        if ($trimmed -match '^([^=]+)\s*=\s*(.*)$') {
            if ($Matches[1].Trim().ToLower() -eq $keyLower) {
                $lines[$i] = "$Key = $Value"
                $found = $true
                break
            }
        }
    }
    if (-not $found) { $lines += "$Key = $Value" }
    Set-Content -Path $Path -Value $lines
}

function Get-IniValue {
    param([string]$Path, [string]$Key, [string]$Default = '')
    if (!(Test-Path $Path)) { return $Default }
    $keyLower = $Key.ToLower()
    Get-Content -Path $Path | ForEach-Object {
        $trimmed = $_.Trim()
        if ($trimmed -eq '' -or $trimmed.StartsWith(';') -or $trimmed.StartsWith('#') -or $trimmed.StartsWith('[')) { return }
        if ($trimmed -match '^([^=]+)\s*=\s*(.*)$') {
            if ($Matches[1].Trim().ToLower() -eq $keyLower) { return $Matches[2].Trim() }
        }
    }
    return $Default
}

# =============================================================================
# Timestamped backup
# =============================================================================
function Backup-Settings {
    if (!(Test-Path $SettingsIni)) { return $null }
    $stamp = Get-Date -Format 'yyyyMMdd_HHmmss'
    $backupPath = Join-Path $BackupDir ("settings_$stamp.ini")
    Copy-Item -Path $SettingsIni -Destination $backupPath -Force
    return $backupPath
}

# =============================================================================
# Build UI
# =============================================================================
$form = New-Object System.Windows.Forms.Form
$form.Text = 'AURA Settings Manager'
$form.Size = New-Object System.Drawing.Size(900, 720)
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.MinimizeBox = $false

# --- Status label (top) ---
$lblStatus = New-Object System.Windows.Forms.Label
$lblStatus.Location = New-Object System.Drawing.Point(12, 8)
$lblStatus.Size = New-Object System.Drawing.Size(860, 20)
$lblStatus.Text = 'Ready'
$lblStatus.ForeColor = [System.Drawing.Color]::Gray
$form.Controls.Add($lblStatus)

function Set-Status {
    param([string]$Message, [System.Drawing.Color]$Color = $null)
    $lblStatus.Text = $Message
    if ($Color -ne $null) { $lblStatus.ForeColor = $Color }
    $form.Refresh()
}

# --- Tab control ---
$tab = New-Object System.Windows.Forms.TabControl
$tab.Location = New-Object System.Drawing.Point(12, 32)
$tab.Size = New-Object System.Drawing.Size(860, 560)
$form.Controls.Add($tab)

# --- Helper: add a labeled control row ---
function Add-ControlRow {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [System.Windows.Forms.Control]$Control,
        [int]$Top,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 200
    )
    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Location = New-Object System.Drawing.Point(12, $Top + 5)
    $lbl.Size = New-Object System.Drawing.Size($LabelWidth, 20)
    $lbl.Text = $Label
    $Parent.Controls.Add($lbl)
    $Control.Location = New-Object System.Drawing.Point($LabelWidth + 16, $Top)
    $Control.Size = New-Object System.Drawing.Size($ControlWidth, 23)
    $Parent.Controls.Add($Control)
    return $Control
}

# --- Helper: add toggle (checkbox) ---
function Add-Toggle {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [string]$CheckedText = 'On',
        [string]$UncheckedText = 'Off'
    )
    $chk = New-Object System.Windows.Forms.CheckBox
    $chk.Text = $UncheckedText
    $chk.AutoSize = $true
    $chk.Tag = @{ Key = $IniKey; CheckedText = $CheckedText; UncheckedText = $UncheckedText }
    $chk.Add_CheckStateChanged({
        $tag = $this.Tag
        if ($this.Checked) { $this.Text = $tag.CheckedText } else { $this.Text = $tag.UncheckedText }
    })
    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Location = New-Object System.Drawing.Point(12, $Top + 5)
    $lbl.Size = New-Object System.Drawing.Size(160, 20)
    $lbl.Text = $Label
    $Parent.Controls.Add($lbl)
    $chk.Location = New-Object System.Drawing.Point(176, $Top)
    $Parent.Controls.Add($chk)
    return $chk
}

# --- Helper: add dropdown (ComboBox) ---
function Add-Dropdown {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [string[]]$Items,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 200
    )
    $cmb = New-Object System.Windows.Forms.ComboBox
    $cmb.DropDownStyle = 'DropDownList'
    $cmb.Items.AddRange($Items)
    $cmb.Tag = $IniKey
    Add-ControlRow -Parent $Parent -Label $Label -Control $cmb -Top $Top -LabelWidth $LabelWidth -ControlWidth $ControlWidth
    return $cmb
}

# --- Helper: add numeric up-down ---
function Add-Numeric {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [decimal]$Minimum,
        [decimal]$Maximum,
        [decimal]$Increment,
        [int]$DecimalPlaces = 0,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 120
    )
    $nud = New-Object System.Windows.Forms.NumericUpDown
    $nud.Minimum = $Minimum
    $nud.Maximum = $Maximum
    $nud.Increment = $Increment
    $nud.DecimalPlaces = $DecimalPlaces
    $nud.Tag = $IniKey
    Add-ControlRow -Parent $Parent -Label $Label -Control $nud -Top $Top -LabelWidth $LabelWidth -ControlWidth $ControlWidth
    return $nud
}


# =============================================================================
# Tab 1: Performance
# =============================================================================
$tabPerformance = New-Object System.Windows.Forms.TabPage
$tabPerformance.Text = 'Performance'
$tab.Controls.Add($tabPerformance)

$cmbFrameRate     = Add-Dropdown -Parent $tabPerformance -Label 'frame_rate'   -IniKey 'frame_rate'   -Top 20  -Items @('30','60','120','144','uncapped')
$cmbUpscaler      = Add-Dropdown -Parent $tabPerformance -Label 'upscaler'     -IniKey 'upscaler'     -Top 60  -Items @('fsr','xess','none','off')
$cmbUpscalerMode  = Add-Dropdown -Parent $tabPerformance -Label 'upscaler_mode'-IniKey 'upscaler_mode'-Top 100 -Items @('performance','balanced','quality','ultra')
$cmbUpscalerSharp = Add-Dropdown -Parent $tabPerformance -Label 'upscaler_sharpening' -IniKey 'upscaler_sharpening' -Top 140 -Items @('0','1','2','3','4','5')
$numTaa           = Add-Numeric   -Parent $tabPerformance -Label 'taa'          -IniKey 'taa'          -Top 180 -Minimum 0 -Maximum 4 -Increment 1
$cmbFrameGen      = Add-Dropdown -Parent $tabPerformance -Label 'frame_generation' -IniKey 'frame_generation' -Top 220 -Items @('off','1x','2x','3x','4x')
$cmbFrameGenerator= Add-Dropdown -Parent $tabPerformance -Label 'frame_generator' -IniKey 'frame_generator' -Top 260 -Items @('xess','fsr','none','off')
$chkMotionBlur    = Add-Toggle    -Parent $tabPerformance -Label 'motion_blur'   -IniKey 'motion_blur'   -Top 300

# =============================================================================
# Tab 2: LOD / Geometry
# =============================================================================
$tabLod = New-Object System.Windows.Forms.TabPage
$tabLod.Text = 'LOD / Geometry'
$tab.Controls.Add($tabLod)

$numTextureDetail = Add-Numeric  -Parent $tabLod -Label 'texture_detail' -IniKey 'texture_detail' -Top 20 -Minimum 0 -Maximum 4 -Increment 1 -DecimalPlaces 2
$numDrawScale     = Add-Numeric  -Parent $tabLod -Label 'draw_scale'     -IniKey 'draw_scale'     -Top 60 -Minimum 10 -Maximum 200 -Increment 10
$numLodScale      = Add-Numeric  -Parent $tabLod -Label 'lod_scale'       -IniKey 'lod_scale'      -Top 100 -Minimum 0.1 -Maximum 2 -Increment 0.05 -DecimalPlaces 2
$numGrassLod      = Add-Numeric  -Parent $tabLod -Label 'grass_lod'       -IniKey 'grass_lod'      -Top 140 -Minimum 0.1 -Maximum 2 -Increment 0.05 -DecimalPlaces 2
$cmbTreeQuality   = Add-Dropdown -Parent $tabLod -Label 'tree_quality'    -IniKey 'tree_quality'   -Top 180 -Items @('low','medium','high','ultra')
$cmbImposterQual  = Add-Dropdown -Parent $tabLod -Label 'imposter_quality' -IniKey 'imposter_quality' -Top 220 -Items @('low','medium','high')


# =============================================================================
# Tab 3: Shadows / GI / RT
# =============================================================================
$tabShadow = New-Object System.Windows.Forms.TabPage
$tabShadow.Text = 'Shadows / GI / RT'
$tab.Controls.Add($tabShadow)

$cmbDirShadowQual   = Add-Dropdown -Parent $tabShadow -Label 'directional_shadow_quality' -IniKey 'directional_shadow_quality' -Top 20   -Items @('low','medium','high','ultra')
$cmbLocalShadowQual = Add-Dropdown -Parent $tabShadow -Label 'local_shadow_quality'       -IniKey 'local_shadow_quality'       -Top 60   -Items @('low','medium','high','ultra')
$cmbGIQual          = Add-Dropdown -Parent $tabShadow -Label 'global_illumination_quality' -IniKey 'global_illumination_quality' -Top 100 -Items @('low','medium','high','ultra')
$cmbLightingQual    = Add-Dropdown -Parent $tabShadow -Label 'lighting_quality'           -IniKey 'lighting_quality'           -Top 140 -Items @('low','medium','high','ultra')
$cmbReflectionQual  = Add-Dropdown -Parent $tabShadow -Label 'reflection_quality'         -IniKey 'reflection_quality'         -Top 180 -Items @('low','medium','high','ultra')
$cmbWaterQual       = Add-Dropdown -Parent $tabShadow -Label 'water_quality'              -IniKey 'water_quality'              -Top 220 -Items @('low','medium','high','ultra')
$chkRtDirShadows    = Add-Toggle -Parent $tabShadow -Label 'rt_directional_shadows'       -IniKey 'rt_directional_shadows'       -Top 260
$chkRtLocalShadows  = Add-Toggle -Parent $tabShadow -Label 'rt_local_shadows'             -IniKey 'rt_local_shadows'             -Top 300
$chkRtLodLight      = Add-Toggle -Parent $tabShadow -Label 'rt_lod_light_shadows'         -IniKey 'rt_lod_light_shadows'         -Top 340
$chkRtDynamic       = Add-Toggle -Parent $tabShadow -Label 'rt_dynamic_shadows'           -IniKey 'rt_dynamic_shadows'           -Top 380
$chkShadowAlpha     = Add-Toggle -Parent $tabShadow -Label 'shadow_alpha_tinted_shadows'   -IniKey 'shadow_alpha_tinted_shadows'   -Top 420

# =============================================================================
# Tab 4: Env / Launch
# =============================================================================
$tabEnv = New-Object System.Windows.Forms.TabPage
$tabEnv.Text = 'Env / Launch'
$tab.Controls.Add($tabEnv)

# LARP_* environment variables display
$lblLarp = New-Object System.Windows.Forms.Label
$lblLarp.Location = New-Object System.Drawing.Point(12, 12)
$lblLarp.Size = New-Object System.Drawing.Size(820, 20)
$lblLarp.Text = 'Active LARP_* environment variables (can override settings.ini at launch):'
$tabEnv.Controls.Add($lblLarp)

$lstLarp = New-Object System.Windows.Forms.ListBox
$lstLarp.Location = New-Object System.Drawing.Point(12, 36)
$lstLarp.Size = New-Object System.Drawing.Size(820, 200)
$lstLarp.ScrollAlwaysVisible = $true
$tabEnv.Controls.Add($lstLarp)

$btnRefreshLarp = New-Object System.Windows.Forms.Button
$btnRefreshLarp.Location = New-Object System.Drawing.Point(12, 244)
$btnRefreshLarp.Size = New-Object System.Drawing.Size(140, 30)
$btnRefreshLarp.Text = 'Refresh Env Vars'
$tabEnv.Controls.Add($btnRefreshLarp)

# Quick preset button
$btnPreset = New-Object System.Windows.Forms.Button
$btnPreset.Location = New-Object System.Drawing.Point(160, 244)
$btnPreset.Size = New-Object System.Drawing.Size(300, 30)
$btnPreset.Text = 'GTX 1660 Ti Safe (30 FPS / FG Off)'
$tabEnv.Controls.Add($btnPreset)

# Launch Aura Launcher button
$btnLaunch = New-Object System.Windows.Forms.Button
$btnLaunch.Location = New-Object System.Drawing.Point(470, 244)
$btnLaunch.Size = New-Object System.Drawing.Size(200, 30)
$btnLaunch.Text = 'Launch Aura Launcher'
$btnLaunch.BackColor = [System.Drawing.Color]::LightGreen
$tabEnv.Controls.Add($btnLaunch)

# =============================================================================
# Bottom action buttons (Save / Cancel / Close)
# =============================================================================
$btnSave = New-Object System.Windows.Forms.Button
$btnSave.Location = New-Object System.Drawing.Point(580, 600)
$btnSave.Size = New-Object System.Drawing.Size(100, 30)
$btnSave.Text = 'Save'
$btnSave.BackColor = [System.Drawing.Color]::LightBlue
$form.Controls.Add($btnSave)

$btnCancel = New-Object System.Windows.Forms.Button
$btnCancel.Location = New-Object System.Drawing.Point(690, 600)
$btnCancel.Size = New-Object System.Drawing.Size(100, 30)
$btnCancel.Text = 'Cancel'
$form.Controls.Add($btnCancel)

$btnClose = New-Object System.Windows.Forms.Button
$btnClose.Location = New-Object System.Drawing.Point(800, 600)
$btnClose.Size = New-Object System.Drawing.Size(72, 30)
$btnClose.Text = 'Close'
$form.Controls.Add($btnClose)



# =============================================================================
# Load settings into controls
# =============================================================================
function Load-Settings {
    $cmbFrameRate.Text   = Get-IniValue -Path $SettingsIni -Key 'frame_rate'
    $cmbUpscaler.Text    = Get-IniValue -Path $SettingsIni -Key 'upscaler'
    $cmbUpscalerMode.Text= Get-IniValue -Path $SettingsIni -Key 'upscaler_mode'
    $cmbUpscalerSharp.Text= Get-IniValue -Path $SettingsIni -Key 'upscaler_sharpening'
    $numTaa.Value        = [decimal](Get-IniValue -Path $SettingsIni -Key 'taa' -Default '0')
    $cmbFrameGen.Text    = Get-IniValue -Path $SettingsIni -Key 'frame_generation'
    $cmbFrameGenerator.Text= Get-IniValue -Path $SettingsIni -Key 'frame_generator'
    $mb = Get-IniValue -Path $SettingsIni -Key 'motion_blur'
    $chkMotionBlur.Checked = ($mb -eq 'on' -or $mb -eq '1' -or $mb -eq 'true')
    $chkMotionBlur.Text    = if ($chkMotionBlur.Checked) { 'On' } else { 'Off' }

    $numTextureDetail.Value = [decimal](Get-IniValue -Path $SettingsIni -Key 'texture_detail' -Default '0')
    $numDrawScale.Value     = [decimal](Get-IniValue -Path $SettingsIni -Key 'draw_scale' -Default '50')
    $numLodScale.Value      = [decimal](Get-IniValue -Path $SettingsIni -Key 'lod_scale' -Default '0.5')
    $numGrassLod.Value      = [decimal](Get-IniValue -Path $SettingsIni -Key 'grass_lod' -Default '0.25')
    $cmbTreeQuality.Text    = Get-IniValue -Path $SettingsIni -Key 'tree_quality'
    $cmbImposterQual.Text   = Get-IniValue -Path $SettingsIni -Key 'imposter_quality'

    $cmbDirShadowQual.Text   = Get-IniValue -Path $SettingsIni -Key 'directional_shadow_quality'
    $cmbLocalShadowQual.Text = Get-IniValue -Path $SettingsIni -Key 'local_shadow_quality'
    $cmbGIQual.Text          = Get-IniValue -Path $SettingsIni -Key 'global_illumination_quality'
    $cmbLightingQual.Text    = Get-IniValue -Path $SettingsIni -Key 'lighting_quality'
    $cmbReflectionQual.Text  = Get-IniValue -Path $SettingsIni -Key 'reflection_quality'
    $cmbWaterQual.Text       = Get-IniValue -Path $SettingsIni -Key 'water_quality'
    $chkRtDirShadows.Checked   = (Get-IniValue -Path $SettingsIni -Key 'rt_directional_shadows'   -eq 'on')
    $chkRtLocalShadows.Checked = (Get-IniValue -Path $SettingsIni -Key 'rt_local_shadows'         -eq 'on')
    $chkRtLodLight.Checked     = (Get-IniValue -Path $SettingsIni -Key 'rt_lod_light_shadows'     -eq 'on')
    $chkRtDynamic.Checked      = (Get-IniValue -Path $SettingsIni -Key 'rt_dynamic_shadows'       -eq 'off')
    $chkShadowAlpha.Checked    = (Get-IniValue -Path $SettingsIni -Key 'shadow_alpha_tinted_shadows' -eq 'on')

    Refresh-LarpList
}

function Refresh-LarpList {
    $lstLarp.Items.Clear()
    $found = $false
    foreach ($kv in [System.Environment]::GetEnvironmentVariables()) {
        if ($kv.Key -like 'LARP_*') {
            $lstLarp.Items.Add("$($kv.Key) = $($kv.Value)")
            $found = $true
        }
    }
    if (-not $found) { $lstLarp.Items.Add('(none found)') }
}

$btnRefreshLarp.Add_Click({ Refresh-LarpList })

$btnPreset.Add_Click({
    $cmbFrameRate.Text   = '30'
    $cmbUpscaler.Text    = 'fsr'
    $cmbUpscalerMode.Text= 'performance'
    $cmbUpscalerSharp.Text= '1'
    $numTaa.Value        = 2
    $cmbFrameGen.Text    = 'off'
    $cmbFrameGenerator.Text= 'off'
    $chkMotionBlur.Checked = $false
    $chkMotionBlur.Text    = 'Off'

    $numTextureDetail.Value = 1
    $numDrawScale.Value     = 50
    $numLodScale.Value      = 0.5
    $numGrassLod.Value      = 0.25
    $cmbTreeQuality.Text    = 'low'
    $cmbImposterQual.Text   = 'low'

    $cmbDirShadowQual.Text   = 'low'
    $cmbLocalShadowQual.Text = 'low'
    $cmbGIQual.Text          = 'low'
    $cmbLightingQual.Text    = 'low'
    $cmbReflectionQual.Text  = 'low'
    $cmbWaterQual.Text       = 'low'
    $chkRtDirShadows.Checked   = $false
    $chkRtLocalShadows.Checked = $false
    $chkRtLodLight.Checked     = $false
    $chkRtDynamic.Checked      = $false
    $chkShadowAlpha.Checked    = $false

    Set-Status 'GTX 1660 Ti Safe preset applied (not saved yet).' ([System.Drawing.Color]::Orange)
})

$btnLaunch.Add_Click({
    if (Test-Path $AuraCmd) {
        Set-Status "Launching: $AuraCmd" ([System.Drawing.Color]::Green)
        Start-Process -FilePath $AuraCmd -WorkingDirectory $AuraRoot
    } else {
        Set-Status "aura.cmd not found at $AuraCmd" ([System.Drawing.Color]::Red)
    }
})

$btnSave.Add_Click({
    try {
        Save-Settings
    } catch {
        Set-Status "Error saving: $($_.Exception.Message)" ([System.Drawing.Color]::Red)
    }
})

$btnCancel.Add_Click({
    Load-Settings
    Set-Status 'Changes discarded.' ([System.Drawing.Color]::Gray)
})

$btnClose.Add_Click({ $form.Close() })
$form.Add_FormClosing({ # =============================================================================
# AURA Settings Manager - Lightweight standalone WinForms UI
# Manages data\7952987A\settings.ini with timestamped backups,
# preserves comments/formatting/unknown keys, shows LARP_* env overrides,
# includes GTX 1660 Ti Safe preset + Launch Aura Launcher button.
# =============================================================================

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

# --- Paths ---
$ScriptDir   = Split-Path -Parent $PSCommandPath
$AuraRoot    = Split-Path -Parent $ScriptDir
$SettingsIni = Join-Path $AuraRoot 'data\7952987A\settings.ini'
$AuraCmd     = Join-Path $AuraRoot 'aura.cmd'
$BackupDir   = Join-Path $AuraRoot 'tools\aura-settings-ui\backups'

if (!(Test-Path $BackupDir)) { New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null }

# =============================================================================
# INI parsing helpers (preserve comments, blank lines, sections, unknown keys)
# =============================================================================
function Get-IniLines {
    param([string]$Path)
    if (!(Test-Path $Path)) { return @() }
    $lines = @()
    Get-Content -Path $Path | ForEach-Object { $lines += $_ }
    return $lines
}

function Set-IniValue {
    param([string]$Path, [string]$Key, [string]$Value)
    if (!(Test-Path $Path)) { Set-Content -Path $Path -Value '' }
    $lines = Get-IniLines -Path $Path
    $found   = $false
    $keyLower = $Key.ToLower()
    for ($i = 0; $i -lt $lines.Count; $i++) {
        $trimmed = $lines[$i].Trim()
        if ($trimmed -eq '' -or $trimmed.StartsWith(';') -or $trimmed.StartsWith('#') -or $trimmed.StartsWith('[')) { continue }
        if ($trimmed -match '^([^=]+)\s*=\s*(.*)$') {
            if ($Matches[1].Trim().ToLower() -eq $keyLower) {
                $lines[$i] = "$Key = $Value"
                $found = $true
                break
            }
        }
    }
    if (-not $found) { $lines += "$Key = $Value" }
    Set-Content -Path $Path -Value $lines
}

function Get-IniValue {
    param([string]$Path, [string]$Key, [string]$Default = '')
    if (!(Test-Path $Path)) { return $Default }
    $keyLower = $Key.ToLower()
    Get-Content -Path $Path | ForEach-Object {
        $trimmed = $_.Trim()
        if ($trimmed -eq '' -or $trimmed.StartsWith(';') -or $trimmed.StartsWith('#') -or $trimmed.StartsWith('[')) { return }
        if ($trimmed -match '^([^=]+)\s*=\s*(.*)$') {
            if ($Matches[1].Trim().ToLower() -eq $keyLower) { return $Matches[2].Trim() }
        }
    }
    return $Default
}

# =============================================================================
# Timestamped backup
# =============================================================================
function Backup-Settings {
    if (!(Test-Path $SettingsIni)) { return $null }
    $stamp = Get-Date -Format 'yyyyMMdd_HHmmss'
    $backupPath = Join-Path $BackupDir ("settings_$stamp.ini")
    Copy-Item -Path $SettingsIni -Destination $backupPath -Force
    return $backupPath
}

# =============================================================================
# Build UI
# =============================================================================
$form = New-Object System.Windows.Forms.Form
$form.Text = 'AURA Settings Manager'
$form.Size = New-Object System.Drawing.Size(900, 720)
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.MinimizeBox = $false

# --- Status label (top) ---
$lblStatus = New-Object System.Windows.Forms.Label
$lblStatus.Location = New-Object System.Drawing.Point(12, 8)
$lblStatus.Size = New-Object System.Drawing.Size(860, 20)
$lblStatus.Text = 'Ready'
$lblStatus.ForeColor = [System.Drawing.Color]::Gray
$form.Controls.Add($lblStatus)

function Set-Status {
    param([string]$Message, [System.Drawing.Color]$Color = $null)
    $lblStatus.Text = $Message
    if ($Color -ne $null) { $lblStatus.ForeColor = $Color }
    $form.Refresh()
}

# --- Tab control ---
$tab = New-Object System.Windows.Forms.TabControl
$tab.Location = New-Object System.Drawing.Point(12, 32)
$tab.Size = New-Object System.Drawing.Size(860, 560)
$form.Controls.Add($tab)

# --- Helper: add a labeled control row ---
function Add-ControlRow {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [System.Windows.Forms.Control]$Control,
        [int]$Top,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 200
    )
    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Location = New-Object System.Drawing.Point(12, $Top + 5)
    $lbl.Size = New-Object System.Drawing.Size($LabelWidth, 20)
    $lbl.Text = $Label
    $Parent.Controls.Add($lbl)
    $Control.Location = New-Object System.Drawing.Point($LabelWidth + 16, $Top)
    $Control.Size = New-Object System.Drawing.Size($ControlWidth, 23)
    $Parent.Controls.Add($Control)
    return $Control
}

# --- Helper: add toggle (checkbox) ---
function Add-Toggle {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [string]$CheckedText = 'On',
        [string]$UncheckedText = 'Off'
    )
    $chk = New-Object System.Windows.Forms.CheckBox
    $chk.Text = $UncheckedText
    $chk.AutoSize = $true
    $chk.Tag = @{ Key = $IniKey; CheckedText = $CheckedText; UncheckedText = $UncheckedText }
    $chk.Add_CheckStateChanged({
        $tag = $this.Tag
        if ($this.Checked) { $this.Text = $tag.CheckedText } else { $this.Text = $tag.UncheckedText }
    })
    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Location = New-Object System.Drawing.Point(12, $Top + 5)
    $lbl.Size = New-Object System.Drawing.Size(160, 20)
    $lbl.Text = $Label
    $Parent.Controls.Add($lbl)
    $chk.Location = New-Object System.Drawing.Point(176, $Top)
    $Parent.Controls.Add($chk)
    return $chk
}

# --- Helper: add dropdown (ComboBox) ---
function Add-Dropdown {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [string[]]$Items,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 200
    )
    $cmb = New-Object System.Windows.Forms.ComboBox
    $cmb.DropDownStyle = 'DropDownList'
    $cmb.Items.AddRange($Items)
    $cmb.Tag = $IniKey
    Add-ControlRow -Parent $Parent -Label $Label -Control $cmb -Top $Top -LabelWidth $LabelWidth -ControlWidth $ControlWidth
    return $cmb
}

# --- Helper: add numeric up-down ---
function Add-Numeric {
    param(
        [System.Windows.Forms.TabPage]$Parent,
        [string]$Label,
        [string]$IniKey,
        [int]$Top,
        [decimal]$Minimum,
        [decimal]$Maximum,
        [decimal]$Increment,
        [int]$DecimalPlaces = 0,
        [int]$LabelWidth = 160,
        [int]$ControlWidth = 120
    )
    $nud = New-Object System.Windows.Forms.NumericUpDown
    $nud.Minimum = $Minimum
    $nud.Maximum = $Maximum
    $nud.Increment = $Increment
    $nud.DecimalPlaces = $DecimalPlaces
    $nud.Tag = $IniKey
    Add-ControlRow -Parent $Parent -Label $Label -Control $nud -Top $Top -LabelWidth $LabelWidth -ControlWidth $ControlWidth
    return $nud
}


# =============================================================================
# Tab 1: Performance
# =============================================================================
$tabPerformance = New-Object System.Windows.Forms.TabPage
$tabPerformance.Text = 'Performance'
$tab.Controls.Add($tabPerformance)

$cmbFrameRate     = Add-Dropdown -Parent $tabPerformance -Label 'frame_rate'   -IniKey 'frame_rate'   -Top 20  -Items @('30','60','120','144','uncapped')
$cmbUpscaler      = Add-Dropdown -Parent $tabPerformance -Label 'upscaler'     -IniKey 'upscaler'     -Top 60  -Items @('fsr','xess','none','off')
$cmbUpscalerMode  = Add-Dropdown -Parent $tabPerformance -Label 'upscaler_mode'-IniKey 'upscaler_mode'-Top 100 -Items @('performance','balanced','quality','ultra')
$cmbUpscalerSharp = Add-Dropdown -Parent $tabPerformance -Label 'upscaler_sharpening' -IniKey 'upscaler_sharpening' -Top 140 -Items @('0','1','2','3','4','5')
$numTaa           = Add-Numeric   -Parent $tabPerformance -Label 'taa'          -IniKey 'taa'          -Top 180 -Minimum 0 -Maximum 4 -Increment 1
$cmbFrameGen      = Add-Dropdown -Parent $tabPerformance -Label 'frame_generation' -IniKey 'frame_generation' -Top 220 -Items @('off','1x','2x','3x','4x')
$cmbFrameGenerator= Add-Dropdown -Parent $tabPerformance -Label 'frame_generator' -IniKey 'frame_generator' -Top 260 -Items @('xess','fsr','none','off')
$chkMotionBlur    = Add-Toggle    -Parent $tabPerformance -Label 'motion_blur'   -IniKey 'motion_blur'   -Top 300

# =============================================================================
# Tab 2: LOD / Geometry
# =============================================================================
$tabLod = New-Object System.Windows.Forms.TabPage
$tabLod.Text = 'LOD / Geometry'
$tab.Controls.Add($tabLod)

$numTextureDetail = Add-Numeric  -Parent $tabLod -Label 'texture_detail' -IniKey 'texture_detail' -Top 20 -Minimum 0 -Maximum 4 -Increment 1 -DecimalPlaces 2
$numDrawScale     = Add-Numeric  -Parent $tabLod -Label 'draw_scale'     -IniKey 'draw_scale'     -Top 60 -Minimum 10 -Maximum 200 -Increment 10
$numLodScale      = Add-Numeric  -Parent $tabLod -Label 'lod_scale'       -IniKey 'lod_scale'      -Top 100 -Minimum 0.1 -Maximum 2 -Increment 0.05 -DecimalPlaces 2
$numGrassLod      = Add-Numeric  -Parent $tabLod -Label 'grass_lod'       -IniKey 'grass_lod'      -Top 140 -Minimum 0.1 -Maximum 2 -Increment 0.05 -DecimalPlaces 2
$cmbTreeQuality   = Add-Dropdown -Parent $tabLod -Label 'tree_quality'    -IniKey 'tree_quality'   -Top 180 -Items @('low','medium','high','ultra')
$cmbImposterQual  = Add-Dropdown -Parent $tabLod -Label 'imposter_quality' -IniKey 'imposter_quality' -Top 220 -Items @('low','medium','high')


# =============================================================================
# Tab 3: Shadows / GI / RT
# =============================================================================
$tabShadow = New-Object System.Windows.Forms.TabPage
$tabShadow.Text = 'Shadows / GI / RT'
$tab.Controls.Add($tabShadow)

$cmbDirShadowQual   = Add-Dropdown -Parent $tabShadow -Label 'directional_shadow_quality' -IniKey 'directional_shadow_quality' -Top 20   -Items @('low','medium','high','ultra')
$cmbLocalShadowQual = Add-Dropdown -Parent $tabShadow -Label 'local_shadow_quality'       -IniKey 'local_shadow_quality'       -Top 60   -Items @('low','medium','high','ultra')
$cmbGIQual          = Add-Dropdown -Parent $tabShadow -Label 'global_illumination_quality' -IniKey 'global_illumination_quality' -Top 100 -Items @('low','medium','high','ultra')
$cmbLightingQual    = Add-Dropdown -Parent $tabShadow -Label 'lighting_quality'           -IniKey 'lighting_quality'           -Top 140 -Items @('low','medium','high','ultra')
$cmbReflectionQual  = Add-Dropdown -Parent $tabShadow -Label 'reflection_quality'         -IniKey 'reflection_quality'         -Top 180 -Items @('low','medium','high','ultra')
$cmbWaterQual       = Add-Dropdown -Parent $tabShadow -Label 'water_quality'              -IniKey 'water_quality'              -Top 220 -Items @('low','medium','high','ultra')
$chkRtDirShadows    = Add-Toggle -Parent $tabShadow -Label 'rt_directional_shadows'       -IniKey 'rt_directional_shadows'       -Top 260
$chkRtLocalShadows  = Add-Toggle -Parent $tabShadow -Label 'rt_local_shadows'             -IniKey 'rt_local_shadows'             -Top 300
$chkRtLodLight      = Add-Toggle -Parent $tabShadow -Label 'rt_lod_light_shadows'         -IniKey 'rt_lod_light_shadows'         -Top 340
$chkRtDynamic       = Add-Toggle -Parent $tabShadow -Label 'rt_dynamic_shadows'           -IniKey 'rt_dynamic_shadows'           -Top 380
$chkShadowAlpha     = Add-Toggle -Parent $tabShadow -Label 'shadow_alpha_tinted_shadows'   -IniKey 'shadow_alpha_tinted_shadows'   -Top 420

# =============================================================================
# Tab 4: Env / Launch
# =============================================================================
$tabEnv = New-Object System.Windows.Forms.TabPage
$tabEnv.Text = 'Env / Launch'
$tab.Controls.Add($tabEnv)

# LARP_* environment variables display
$lblLarp = New-Object System.Windows.Forms.Label
$lblLarp.Location = New-Object System.Drawing.Point(12, 12)
$lblLarp.Size = New-Object System.Drawing.Size(820, 20)
$lblLarp.Text = 'Active LARP_* environment variables (can override settings.ini at launch):'
$tabEnv.Controls.Add($lblLarp)

$lstLarp = New-Object System.Windows.Forms.ListBox
$lstLarp.Location = New-Object System.Drawing.Point(12, 36)
$lstLarp.Size = New-Object System.Drawing.Size(820, 200)
$lstLarp.ScrollAlwaysVisible = $true
$tabEnv.Controls.Add($lstLarp)

$btnRefreshLarp = New-Object System.Windows.Forms.Button
$btnRefreshLarp.Location = New-Object System.Drawing.Point(12, 244)
$btnRefreshLarp.Size = New-Object System.Drawing.Size(140, 30)
$btnRefreshLarp.Text = 'Refresh Env Vars'
$tabEnv.Controls.Add($btnRefreshLarp)

# Quick preset button
$btnPreset = New-Object System.Windows.Forms.Button
$btnPreset.Location = New-Object System.Drawing.Point(160, 244)
$btnPreset.Size = New-Object System.Drawing.Size(300, 30)
$btnPreset.Text = 'GTX 1660 Ti Safe (30 FPS / FG Off)'
$tabEnv.Controls.Add($btnPreset)

# Launch Aura Launcher button
$btnLaunch = New-Object System.Windows.Forms.Button
$btnLaunch.Location = New-Object System.Drawing.Point(470, 244)
$btnLaunch.Size = New-Object System.Drawing.Size(200, 30)
$btnLaunch.Text = 'Launch Aura Launcher'
$btnLaunch.BackColor = [System.Drawing.Color]::LightGreen
$tabEnv.Controls.Add($btnLaunch)

# =============================================================================
# Bottom action buttons (Save / Cancel / Close)
# =============================================================================
$btnSave = New-Object System.Windows.Forms.Button
$btnSave.Location = New-Object System.Drawing.Point(580, 600)
$btnSave.Size = New-Object System.Drawing.Size(100, 30)
$btnSave.Text = 'Save'
$btnSave.BackColor = [System.Drawing.Color]::LightBlue
$form.Controls.Add($btnSave)

$btnCancel = New-Object System.Windows.Forms.Button
$btnCancel.Location = New-Object System.Drawing.Point(690, 600)
$btnCancel.Size = New-Object System.Drawing.Size(100, 30)
$btnCancel.Text = 'Cancel'
$form.Controls.Add($btnCancel)

$btnClose = New-Object System.Windows.Forms.Button
$btnClose.Location = New-Object System.Drawing.Point(800, 600)
$btnClose.Size = New-Object System.Drawing.Size(72, 30)
$btnClose.Text = 'Close'
$form.Controls.Add($btnClose)



# =============================================================================
# Load settings into controls
# =============================================================================
function Load-Settings {
    $cmbFrameRate.Text   = Get-IniValue -Path $SettingsIni -Key 'frame_rate'
    $cmbUpscaler.Text    = Get-IniValue -Path $SettingsIni -Key 'upscaler'
    $cmbUpscalerMode.Text= Get-IniValue -Path $SettingsIni -Key 'upscaler_mode'
    $cmbUpscalerSharp.Text= Get-IniValue -Path $SettingsIni -Key 'upscaler_sharpening'
    $numTaa.Value        = [decimal](Get-IniValue -Path $SettingsIni -Key 'taa' -Default '0')
    $cmbFrameGen.Text    = Get-IniValue -Path $SettingsIni -Key 'frame_generation'
    $cmbFrameGenerator.Text= Get-IniValue -Path $SettingsIni -Key 'frame_generator'
    $mb = Get-IniValue -Path $SettingsIni -Key 'motion_blur'
    $chkMotionBlur.Checked = ($mb -eq 'on' -or $mb -eq '1' -or $mb -eq 'true')
    $chkMotionBlur.Text    = if ($chkMotionBlur.Checked) { 'On' } else { 'Off' }

    $numTextureDetail.Value = [decimal](Get-IniValue -Path $SettingsIni -Key 'texture_detail' -Default '0')
    $numDrawScale.Value     = [decimal](Get-IniValue -Path $SettingsIni -Key 'draw_scale' -Default '50')
    $numLodScale.Value      = [decimal](Get-IniValue -Path $SettingsIni -Key 'lod_scale' -Default '0.5')
    $numGrassLod.Value      = [decimal](Get-IniValue -Path $SettingsIni -Key 'grass_lod' -Default '0.25')
    $cmbTreeQuality.Text    = Get-IniValue -Path $SettingsIni -Key 'tree_quality'
    $cmbImposterQual.Text   = Get-IniValue -Path $SettingsIni -Key 'imposter_quality'

    $cmbDirShadowQual.Text   = Get-IniValue -Path $SettingsIni -Key 'directional_shadow_quality'
    $cmbLocalShadowQual.Text = Get-IniValue -Path $SettingsIni -Key 'local_shadow_quality'
    $cmbGIQual.Text          = Get-IniValue -Path $SettingsIni -Key 'global_illumination_quality'
    $cmbLightingQual.Text    = Get-IniValue -Path $SettingsIni -Key 'lighting_quality'
    $cmbReflectionQual.Text  = Get-IniValue -Path $SettingsIni -Key 'reflection_quality'
    $cmbWaterQual.Text       = Get-IniValue -Path $SettingsIni -Key 'water_quality'
    $chkRtDirShadows.Checked   = (Get-IniValue -Path $SettingsIni -Key 'rt_directional_shadows'   -eq 'on')
    $chkRtLocalShadows.Checked = (Get-IniValue -Path $SettingsIni -Key 'rt_local_shadows'         -eq 'on')
    $chkRtLodLight.Checked     = (Get-IniValue -Path $SettingsIni -Key 'rt_lod_light_shadows'     -eq 'on')
    $chkRtDynamic.Checked      = (Get-IniValue -Path $SettingsIni -Key 'rt_dynamic_shadows'       -eq 'off')
    $chkShadowAlpha.Checked    = (Get-IniValue -Path $SettingsIni -Key 'shadow_alpha_tinted_shadows' -eq 'on')

    Refresh-LarpList
}

function Refresh-LarpList {
    $lstLarp.Items.Clear()
    $found = $false
    foreach ($kv in [System.Environment]::GetEnvironmentVariables()) {
        if ($kv.Key -like 'LARP_*') {
            $lstLarp.Items.Add("$($kv.Key) = $($kv.Value)")
            $found = $true
        }
    }
    if (-not $found) { $lstLarp.Items.Add('(none found)') }
}

$btnRefreshLarp.Add_Click({ Refresh-LarpList })

$btnPreset.Add_Click({
    $cmbFrameRate.Text   = '30'
    $cmbUpscaler.Text    = 'fsr'
    $cmbUpscalerMode.Text= 'performance'
    $cmbUpscalerSharp.Text= '1'
    $numTaa.Value        = 2
    $cmbFrameGen.Text    = 'off'
    $cmbFrameGenerator.Text= 'off'
    $chkMotionBlur.Checked = $false
    $chkMotionBlur.Text    = 'Off'

    $numTextureDetail.Value = 1
    $numDrawScale.Value     = 50
    $numLodScale.Value      = 0.5
    $numGrassLod.Value      = 0.25
    $cmbTreeQuality.Text    = 'low'
    $cmbImposterQual.Text   = 'low'

    $cmbDirShadowQual.Text   = 'low'
    $cmbLocalShadowQual.Text = 'low'
    $cmbGIQual.Text          = 'low'
    $cmbLightingQual.Text    = 'low'
    $cmbReflectionQual.Text  = 'low'
    $cmbWaterQual.Text       = 'low'
    $chkRtDirShadows.Checked   = $false
    $chkRtLocalShadows.Checked = $false
    $chkRtLodLight.Checked     = $false
    $chkRtDynamic.Checked      = $false
    $chkShadowAlpha.Checked    = $false

    Set-Status 'GTX 1660 Ti Safe preset applied (not saved yet).' ([System.Drawing.Color]::Orange)
})

$btnLaunch.Add_Click({
    if (Test-Path $AuraCmd) {
        Set-Status "Launching: $AuraCmd" ([System.Drawing.Color]::Green)
        Start-Process -FilePath $AuraCmd -WorkingDirectory $AuraRoot
    } else {
        Set-Status "aura.cmd not found at $AuraCmd" ([System.Drawing.Color]::Red)
    }
})

$btnSave.Add_Click({
    try {
        Save-Settings
    } catch {
        Set-Status "Error saving: $($_.Exception.Message)" ([System.Drawing.Color]::Red)
    }
})

$btnCancel.Add_Click({
    Load-Settings
    Set-Status 'Changes discarded.' ([System.Drawing.Color]::Gray)
})

$btnClose.Add_Click({ $form.Close() })
$form.Add_FormClosing({ $form.Cancel = $false })

Load-Settings
$form.Add_Shown({ $form.Activate() })

[System.Windows.Forms.Application]::Run($form)
.Cancel = $false })

Load-Settings
$form.Add_Shown({ $form.Activate() })

[System.Windows.Forms.Application]::Run($form)

