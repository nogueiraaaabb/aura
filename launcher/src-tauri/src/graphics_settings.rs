use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;

use crate::settings;

pub const BACKUP_SUBFOLDER: &str = "backups";

#[derive(Clone, Copy)]
pub struct BindingDef {
    pub section: &'static str,
    pub key: &'static str,
    pub default_value: &'static str,
}

/// The 44 graphics controls shown in the Graphics tab, in the same order as
/// the AuraSettings reference so first-time key insertion matches it.
pub const BINDINGS: &[BindingDef] = &[
    BindingDef { section: "", key: "frame_rate", default_value: "30" },
    BindingDef { section: "", key: "frame_generation", default_value: "off" },
    BindingDef { section: "", key: "frame_generator", default_value: "xess" },
    BindingDef { section: "", key: "upscaler", default_value: "fsr" },
    BindingDef { section: "", key: "upscaler_mode", default_value: "quality" },
    BindingDef { section: "picture", key: "upscaler_sharpening", default_value: "0.6" },
    BindingDef { section: "", key: "taa", default_value: "2" },
    BindingDef { section: "", key: "motion_blur", default_value: "off" },
    BindingDef { section: "", key: "motion_blur_limit", default_value: "4" },
    BindingDef { section: "", key: "resolution", default_value: "default" },
    BindingDef { section: "picture", key: "draw_scale", default_value: "75%" },
    BindingDef { section: "", key: "texture_quality", default_value: "low" },
    BindingDef { section: "picture", key: "texture_detail", default_value: "1 level down" },
    BindingDef { section: "untested", key: "lod_scale", default_value: "0.5" },
    BindingDef { section: "untested", key: "tree_quality", default_value: "low" },
    BindingDef { section: "untested", key: "imposter_quality", default_value: "low" },
    BindingDef { section: "untested", key: "grass_lod", default_value: "0.25" },
    BindingDef { section: "untested", key: "small_cull_threshold", default_value: "4" },
    BindingDef { section: "untested", key: "vehicle_hd_count", default_value: "1" },
    BindingDef { section: "untested", key: "max_tex_upgrades_per_frame", default_value: "20" },
    BindingDef { section: "untested", key: "rt_dynamic_shadows", default_value: "off" },
    BindingDef { section: "untested", key: "rt_lod_light_shadows", default_value: "off" },
    BindingDef { section: "", key: "rt_directional_shadows", default_value: "low" },
    BindingDef { section: "", key: "rt_local_shadows", default_value: "low" },
    BindingDef { section: "", key: "bvh_quality", default_value: "low" },
    BindingDef { section: "untested", key: "shadow_long_shadows", default_value: "off" },
    BindingDef { section: "untested", key: "shadow_particle_shadows", default_value: "off" },
    BindingDef { section: "untested", key: "shadow_grass_shadows", default_value: "low" },
    BindingDef { section: "untested", key: "shadow_soft_shadows", default_value: "low" },
    BindingDef { section: "untested", key: "directional_shadow_quality", default_value: "low" },
    BindingDef { section: "untested", key: "local_shadow_quality", default_value: "low" },
    BindingDef { section: "untested", key: "global_illumination_quality", default_value: "low" },
    BindingDef { section: "untested", key: "lighting_quality", default_value: "low" },
    BindingDef { section: "untested", key: "reflection_quality", default_value: "low" },
    BindingDef { section: "untested", key: "mirror_quality", default_value: "low" },
    BindingDef { section: "untested", key: "volumetrics_quality", default_value: "low" },
    BindingDef { section: "untested", key: "volumetrics_lighting_quality", default_value: "low" },
    BindingDef { section: "untested", key: "water_quality", default_value: "low" },
    BindingDef { section: "untested", key: "water_lighting_quality", default_value: "low" },
    BindingDef { section: "untested", key: "water_simulation_quality", default_value: "low" },
    BindingDef { section: "untested", key: "subsurface_scatter_quality", default_value: "medium" },
    BindingDef { section: "untested", key: "particle_quality", default_value: "low" },
    BindingDef { section: "untested", key: "decal_quality", default_value: "low" },
    BindingDef { section: "untested", key: "ssro_sample_count", default_value: "1" },
];

const GTX_1660_PRESET_ENTRIES: &[(&str, &str, &str)] = &[
    ("", "resolution", "1280x720"),
    ("", "upscaler", "fsr"),
    ("", "upscaler_mode", "quality"),
    ("", "frame_rate", "30"),
    ("", "frame_generation", "off"),
    ("", "motion_blur", "off"),
    ("", "texture_quality", "low"),
    ("", "rt_directional_shadows", "low"),
    ("", "rt_local_shadows", "low"),
    ("", "bvh_quality", "low"),
    ("picture", "upscaler_sharpening", "0.6"),
    ("picture", "draw_scale", "75%"),
    ("picture", "texture_detail", "1 level down"),
    ("untested", "lod_scale", "0.5"),
    ("untested", "grass_lod", "0.25"),
    ("untested", "small_cull_threshold", "4"),
    ("untested", "max_tex_upgrades_per_frame", "20"),
    ("untested", "tree_quality", "low"),
    ("untested", "imposter_quality", "low"),
    ("untested", "vehicle_hd_count", "1"),
    ("untested", "shadow_grass_shadows", "low"),
    ("untested", "shadow_particle_shadows", "off"),
    ("untested", "shadow_long_shadows", "off"),
    ("untested", "shadow_soft_shadows", "low"),
    ("untested", "directional_shadow_quality", "low"),
    ("untested", "local_shadow_quality", "low"),
    ("untested", "global_illumination_quality", "low"),
    ("untested", "lighting_quality", "low"),
    ("untested", "reflection_quality", "low"),
    ("untested", "mirror_quality", "low"),
    ("untested", "volumetrics_quality", "low"),
    ("untested", "volumetrics_lighting_quality", "low"),
    ("untested", "water_quality", "low"),
    ("untested", "water_lighting_quality", "low"),
    ("untested", "water_simulation_quality", "low"),
    ("untested", "subsurface_scatter_quality", "medium"),
    ("untested", "particle_quality", "low"),
    ("untested", "decal_quality", "low"),
    ("untested", "rt_lod_light_shadows", "off"),
    ("untested", "rt_dynamic_shadows", "off"),
    ("untested", "ssro_sample_count", "1"),
];

pub fn gtx_1660_preset() -> BTreeMap<String, String> {
    GTX_1660_PRESET_ENTRIES
        .iter()
        .map(|(_, key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

pub fn four_gb_preset() -> BTreeMap<String, String> {
    let mut preset = gtx_1660_preset();
    preset.insert("upscaler_mode".to_owned(), "balanced".to_owned());
    preset.insert("texture_detail".to_owned(), "2 levels down".to_owned());
    preset
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presets {
    pub gtx1660: BTreeMap<String, String>,
    pub four_gb: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsSettings {
    pub path: String,
    pub backup_dir: String,
    pub exists: bool,
    pub values: BTreeMap<String, String>,
    pub presets: Presets,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphicsSaveResult {
    pub path: String,
    pub backup_path: Option<String>,
    pub updated: usize,
    pub unchanged: usize,
}

/// Line-preserving INI document, ported from AuraSettings' `IniDocument`.
pub struct IniDocument {
    lines: Vec<String>,
    file_path: PathBuf,
}

impl IniDocument {
    pub fn new(file_path: PathBuf) -> Self {
        Self { lines: Vec::new(), file_path }
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    pub fn load(path: &Path) -> Result<Self> {
        let mut document = Self::new(path.to_owned());
        match fs::metadata(path) {
            Ok(metadata) if metadata.is_file() => {
                let bytes = fs::read(path).with_context(|| format!("Reading {}", path.display()))?;
                let raw = String::from_utf8_lossy(&bytes);
                let text = raw.strip_prefix('\u{feff}').unwrap_or(raw.as_ref());
                document.lines = split_lines(text);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).with_context(|| format!("Reading {}", path.display())),
        }
        Ok(document)
    }

    pub fn get_value(&self, preferred_section: &str, key: &str, default_value: Option<&str>) -> Option<String> {
        let mut section = "";
        let mut fallback: Option<String> = None;
        for line in &self.lines {
            let trimmed = line.trim();
            if let Some(header) = parse_section_header(trimmed) {
                section = header;
            } else if let Some((parsed_key, value, _)) = try_parse_key_value(line)
                && parsed_key.eq_ignore_ascii_case(key)
            {
                if section.eq_ignore_ascii_case(preferred_section) {
                    return Some(value);
                }
                if fallback.is_none() {
                    fallback = Some(value);
                }
            }
        }
        fallback.or_else(|| default_value.map(str::to_owned))
    }

    pub fn set_value(&mut self, target_section: &str, key: &str, new_value: &str) {
        let mut section = "";
        let mut preferred: Option<(usize, String, String, String)> = None;
        let mut fallback: Option<(usize, String, String, String)> = None;
        for (index, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim();
            if let Some(header) = parse_section_header(trimmed) {
                section = header;
                continue;
            }
            if let Some((parsed_key, _, inline_comment)) = try_parse_key_value(line)
                && parsed_key.eq_ignore_ascii_case(key)
            {
                let indent = extract_leading_whitespace(line).to_owned();
                if section.eq_ignore_ascii_case(target_section) {
                    preferred = Some((index, inline_comment, indent, parsed_key));
                    break;
                }
                if fallback.is_none() {
                    fallback = Some((index, inline_comment, indent, parsed_key));
                }
            }
        }
        if let Some((index, comment, indent, original_key)) = preferred.or(fallback) {
            self.lines[index] = format!("{indent}{original_key} = {new_value}{comment}");
        } else {
            let new_line = format!("{key} = {new_value}");
            self.insert_new_key(target_section, &new_line);
        }
    }

    fn insert_new_key(&mut self, target_section: &str, new_line: &str) {
        if target_section.is_empty() {
            if let Some(first_header) = self
                .lines
                .iter()
                .position(|line| parse_section_header(line.trim()).is_some())
            {
                let mut index = first_header;
                while index > 0 && self.lines[index - 1].trim().is_empty() {
                    index -= 1;
                }
                self.lines.insert(index, new_line.to_owned());
            } else {
                self.lines.push(new_line.to_owned());
            }
            return;
        }

        let mut target_header: Option<usize> = None;
        let mut next_header: Option<usize> = None;
        for (index, line) in self.lines.iter().enumerate() {
            if let Some(header) = parse_section_header(line.trim()) {
                if target_header.is_some() {
                    next_header = Some(index);
                    break;
                }
                if header.eq_ignore_ascii_case(target_section) {
                    target_header = Some(index);
                }
            }
        }
        if let Some(header_index) = target_header {
            let mut index = next_header.unwrap_or(self.lines.len());
            while index > header_index + 1 && self.lines[index - 1].trim().is_empty() {
                index -= 1;
            }
            self.lines.insert(index, new_line.to_owned());
            return;
        }
        if self.lines.last().is_some_and(|line| !line.trim().is_empty()) {
            self.lines.push(String::new());
        }
        self.lines.push(format!("[{target_section}]"));
        self.lines.push(new_line.to_owned());
    }

    pub fn save_with_backup(&mut self, file_path: &Path, backup_subfolder: &str) -> Result<Option<PathBuf>> {
        if let Some(parent) = file_path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
        }
        let backup = create_timestamped_backup(file_path, backup_subfolder)?;
        let mut data = String::new();
        for line in &self.lines {
            data.push_str(line);
            data.push_str("\r\n");
        }
        settings::atomic_write(file_path, data.as_bytes())?;
        self.file_path = file_path.to_owned();
        Ok(backup)
    }
}

fn split_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut current));
            }
            '\n' => lines.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

fn is_comment_or_blank(trimmed: &str) -> bool {
    trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#')
}

fn parse_section_header(trimmed: &str) -> Option<&str> {
    if trimmed.len() >= 2 && trimmed.starts_with('[') && trimmed.ends_with(']') {
        Some(trimmed[1..trimmed.len() - 1].trim())
    } else {
        None
    }
}

fn try_parse_key_value(line: &str) -> Option<(String, String, String)> {
    let trimmed = line.trim();
    if is_comment_or_blank(trimmed) || parse_section_header(trimmed).is_some() {
        return None;
    }
    let equals = line.find('=')?;
    if equals == 0 {
        return None;
    }
    let key = line[..equals].trim().to_owned();
    if key.is_empty() {
        return None;
    }
    let rest = &line[equals + 1..];
    let (value, inline_comment) = match rest.find([';', '#']) {
        Some(index) => (
            rest[..index].trim().to_owned(),
            format!(" {}", rest[index..].trim()),
        ),
        None => (rest.trim().to_owned(), String::new()),
    };
    Some((key, value, inline_comment))
}

fn extract_leading_whitespace(line: &str) -> &str {
    let end = line
        .char_indices()
        .find(|(_, ch)| *ch != ' ' && *ch != '\t')
        .map_or(line.len(), |(index, _)| index);
    &line[..end]
}

pub fn create_timestamped_backup(file_path: &Path, backup_subfolder: &str) -> Result<Option<PathBuf>> {
    if !file_path.is_file() {
        return Ok(None);
    }
    let stamp = local_timestamp();
    create_backup_with_stamp(file_path, backup_subfolder, &stamp)
}

fn create_backup_with_stamp(
    file_path: &Path,
    backup_subfolder: &str,
    stamp: &str,
) -> Result<Option<PathBuf>> {
    if !file_path.is_file() {
        return Ok(None);
    }
    let parent = file_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let backup_dir = if backup_subfolder.is_empty() {
        parent.to_owned()
    } else {
        parent.join(backup_subfolder)
    };
    fs::create_dir_all(&backup_dir).with_context(|| format!("Creating {}", backup_dir.display()))?;
    let file_name = file_path
        .file_name()
        .context("Settings file has no file name")?
        .to_string_lossy();
    let mut candidate = backup_dir.join(format!("{file_name}.bak_{stamp}"));
    let mut counter = 1;
    while candidate.exists() {
        candidate = backup_dir.join(format!("{file_name}.bak_{stamp}_{counter}"));
        counter += 1;
    }
    fs::copy(file_path, &candidate)
        .with_context(|| format!("Backing up {} to {}", file_path.display(), candidate.display()))?;
    Ok(Some(candidate))
}

#[cfg(windows)]
fn local_timestamp() -> String {
    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

#[cfg(not(windows))]
fn local_timestamp() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let days = (seconds / 86_400) as i64;
    let remaining = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}_{:02}{:02}{:02}",
        remaining / 3_600,
        (remaining % 3_600) / 60,
        remaining % 60
    )
}

#[cfg(not(windows))]
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (year + i64::from(month <= 2), month, day)
}

pub fn path(data_dir: &Path) -> PathBuf {
    settings::path(data_dir)
}

pub fn backup_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("7952987A").join(BACKUP_SUBFOLDER)
}

pub fn load(data_dir: &Path) -> Result<GraphicsSettings> {
    let file_path = path(data_dir);
    let exists = file_path.is_file();
    let document = IniDocument::load(&file_path)?;
    let mut values = BTreeMap::new();
    for binding in BINDINGS {
        let value = document
            .get_value(binding.section, binding.key, None)
            .unwrap_or_else(|| binding.default_value.to_owned());
        values.insert(binding.key.to_owned(), value);
    }
    Ok(GraphicsSettings {
        path: file_path.to_string_lossy().into_owned(),
        backup_dir: backup_dir(data_dir).to_string_lossy().into_owned(),
        exists,
        values,
        presets: Presets {
            gtx1660: gtx_1660_preset(),
            four_gb: four_gb_preset(),
        },
    })
}

pub fn save(
    data_dir: &Path,
    values: &BTreeMap<String, String>,
    loaded: &BTreeMap<String, String>,
) -> Result<GraphicsSaveResult> {
    for key in values.keys() {
        ensure!(
            BINDINGS.iter().any(|binding| binding.key == key),
            "Unknown graphics setting {key}"
        );
    }
    let file_path = path(data_dir);
    let mut document = IniDocument::load(&file_path)?;
    let mut updated = 0usize;
    let mut unchanged = 0usize;
    for binding in BINDINGS {
        let mut text = values
            .get(binding.key)
            .cloned()
            .with_context(|| format!("Missing value for {}", binding.key))?;
        if binding.key.eq_ignore_ascii_case("frame_rate") {
            text = "30".to_owned();
        }
        let present = document.get_value(binding.section, binding.key, None).is_some();
        if present && loaded.get(binding.key).is_some_and(|value| value == &text) {
            unchanged += 1;
            continue;
        }
        document.set_value(binding.section, binding.key, &text);
        updated += 1;
    }
    let backup = document.save_with_backup(&file_path, BACKUP_SUBFOLDER)?;
    Ok(GraphicsSaveResult {
        path: file_path.to_string_lossy().into_owned(),
        backup_path: backup.map(|path| path.to_string_lossy().into_owned()),
        updated,
        unchanged,
    })
}

pub fn open_in_notepad(data_dir: &Path) -> Result<()> {
    let file_path = path(data_dir);
    ensure!(
        file_path.is_file(),
        "settings.ini does not exist yet at {}. Click Save Changes to create it.",
        file_path.display()
    );
    Command::new("notepad.exe")
        .arg(&file_path)
        .spawn()
        .with_context(|| format!("Opening {}", file_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(lines: &[&str]) -> IniDocument {
        IniDocument {
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            file_path: PathBuf::new(),
        }
    }

    fn defaults_values() -> BTreeMap<String, String> {
        BINDINGS
            .iter()
            .map(|binding| (binding.key.to_owned(), binding.default_value.to_owned()))
            .collect()
    }

    #[test]
    fn bindings_and_presets_match_reference_shape() {
        assert_eq!(BINDINGS.len(), 44);
        let gtx = gtx_1660_preset();
        let four = four_gb_preset();
        assert_eq!(gtx.len(), 41);
        assert_eq!(four.len(), 41);
        for binding in BINDINGS {
            let _ = binding.default_value;
        }
        for (key, value) in &gtx {
            assert!(BINDINGS.iter().any(|binding| binding.key == key), "preset key {key}");
            if key != "upscaler_mode" && key != "texture_detail" {
                assert_eq!(four.get(key), Some(value), "4 GB override leaked into {key}");
            }
        }
        assert_eq!(gtx["upscaler_mode"], "quality");
        assert_eq!(gtx["texture_detail"], "1 level down");
        assert_eq!(four["upscaler_mode"], "balanced");
        assert_eq!(four["texture_detail"], "2 levels down");
        assert_eq!(four["resolution"], "1280x720");
        assert_eq!(four["upscaler_sharpening"], "0.6");
        assert_eq!(four["draw_scale"], "75%");
        assert_eq!(four["frame_generation"], "off");
        assert_eq!(four["ssro_sample_count"], "1");
    }

    #[test]
    fn get_value_prefers_the_requested_section_then_falls_back() {
        let document = doc(&[
            "frame_rate = 60 ; root",
            "[picture]",
            "frame_rate = 40",
            "[untested]",
            "FRAME_RATE = 30",
            "water_quality = high",
        ]);
        assert_eq!(document.get_value("", "frame_rate", None).as_deref(), Some("60"));
        assert_eq!(document.get_value("picture", "frame_rate", None).as_deref(), Some("40"));
        assert_eq!(document.get_value("untested", "frame_rate", None).as_deref(), Some("30"));
        assert_eq!(document.get_value("missing", "frame_rate", None).as_deref(), Some("60"));
        assert_eq!(document.get_value("untested", "water_quality", None).as_deref(), Some("high"));
        assert_eq!(document.get_value("", "missing", Some("fallback")).as_deref(), Some("fallback"));
        assert_eq!(document.get_value("", "missing", None), None);
    }

    #[test]
    fn set_value_preserves_indent_key_case_and_inline_comments() {
        let mut document = doc(&[
            "; header",
            "  upscaler_mode = quality ; keep root note",
            "[picture]",
            "\tupscaler_sharpening = 0.2 # sharpening note",
            "[untested]",
            "water_quality = low",
        ]);
        document.set_value("", "upscaler_mode", "balanced");
        assert_eq!(document.lines()[1], "  upscaler_mode = balanced ; keep root note");

        document.set_value("picture", "UPSCALER_SHARPENING", "0.6");
        assert_eq!(document.lines()[3], "\tupscaler_sharpening = 0.6 # sharpening note");

        // A key found only in another section is updated in place (first match).
        document.set_value("", "water_quality", "medium");
        assert_eq!(document.lines()[5], "water_quality = medium");
    }

    #[test]
    fn set_value_inserts_new_keys_using_reference_section_rules() {
        let mut document = doc(&[
            "; comment",
            "",
            "[picture]",
            "gamma = default",
            "",
            "[untested]",
            "water_quality = low",
            "",
            "[other]",
            "foo = bar",
        ]);
        document.set_value("", "frame_rate", "30");
        assert_eq!(document.lines()[1], "frame_rate = 30");
        assert_eq!(document.lines()[3], "[picture]");

        document.set_value("picture", "draw_scale", "75%");
        assert_eq!(document.lines()[5], "draw_scale = 75%");

        document.set_value("untested", "lod_scale", "0.5");
        let lines = document.lines().to_vec();
        let untested_header = lines.iter().position(|line| line == "[untested]").unwrap();
        assert_eq!(lines[untested_header + 1], "water_quality = low");
        assert_eq!(lines[untested_header + 2], "lod_scale = 0.5");
        assert_eq!(lines[untested_header + 3], "");

        document.set_value("brandnew", "alpha", "1");
        let lines = document.lines().to_vec();
        let len = lines.len();
        assert_eq!(&lines[len - 3..], ["", "[brandnew]", "alpha = 1"]);
    }

    #[test]
    fn set_value_appends_missing_section_without_touching_existing_blank_line() {
        let mut document = doc(&["[picture]", "gamma = default", ""]);
        document.set_value("untested", "water_quality", "low");
        assert_eq!(
            document.lines(),
            ["[picture]", "gamma = default", "", "[untested]", "water_quality = low"]
        );

        let mut root_only = doc(&["frame_rate = 30"]);
        root_only.set_value("", "taa", "2");
        assert_eq!(root_only.lines(), ["frame_rate = 30", "taa = 2"]);
    }

    #[test]
    fn timestamped_backup_uses_expected_name_and_collision_suffixes() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("settings.ini");
        fs::write(&source, "frame_rate = 30\n").unwrap();

        let first = create_backup_with_stamp(&source, "backups", "20260102_030405")
            .unwrap()
            .unwrap();
        assert_eq!(first.file_name().unwrap().to_string_lossy(), "settings.ini.bak_20260102_030405");
        assert_eq!(fs::read_to_string(&first).unwrap(), "frame_rate = 30\n");

        let second = create_backup_with_stamp(&source, "backups", "20260102_030405")
            .unwrap()
            .unwrap();
        assert_eq!(second.file_name().unwrap().to_string_lossy(), "settings.ini.bak_20260102_030405_1");
        let third = create_backup_with_stamp(&source, "backups", "20260102_030405")
            .unwrap()
            .unwrap();
        assert_eq!(third.file_name().unwrap().to_string_lossy(), "settings.ini.bak_20260102_030405_2");

        let live = create_timestamped_backup(&source, "backups").unwrap().unwrap();
        let live_name = live.file_name().unwrap().to_string_lossy().into_owned();
        assert!(live_name.starts_with("settings.ini.bak_"));
        let suffix = &live_name["settings.ini.bak_".len()..];
        assert_eq!(suffix.len(), 15);
        assert_eq!(&suffix[8..9], "_");

        assert!(create_timestamped_backup(&temp.path().join("missing.ini"), "backups").unwrap().is_none());
    }

    #[test]
    fn save_with_backup_writes_utf8_without_bom_and_crlf() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("7952987A").join("settings.ini");
        let mut document = IniDocument::new(target.clone());
        document.set_value("", "frame_rate", "30");
        document.set_value("untested", "water_quality", "low");

        let backup = document.save_with_backup(&target, "backups").unwrap();
        assert!(backup.is_none());
        let bytes = fs::read(&target).unwrap();
        assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert_eq!(String::from_utf8(bytes).unwrap(), "frame_rate = 30\r\n\r\n[untested]\r\nwater_quality = low\r\n");

        let before = fs::read(&target).unwrap();
        let mut second = IniDocument::load(&target).unwrap();
        second.set_value("", "frame_rate", "30");
        let backup = second.save_with_backup(&target, "backups").unwrap().unwrap();
        assert!(backup.starts_with(temp.path().join("7952987A").join("backups")));
        assert_eq!(fs::read(&backup).unwrap(), before);
    }

    #[test]
    fn load_strips_bom_and_returns_defaults_for_missing_keys() {
        let temp = tempfile::tempdir().unwrap();
        let target = path(temp.path());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"\xEF\xBB\xBFframe_rate = 60 ; cap\r\n[picture]\r\ntexture_detail = 2 levels down\r\n").unwrap();

        let loaded = load(temp.path()).unwrap();
        assert!(loaded.exists);
        assert_eq!(loaded.values["frame_rate"], "60");
        assert_eq!(loaded.values["texture_detail"], "2 levels down");
        assert_eq!(loaded.values["water_quality"], "low");
        assert_eq!(loaded.values["frame_generation"], "off");

        let missing_dir = temp.path().join("missing-data");
        let missing = load(&missing_dir).unwrap();
        assert!(!missing.exists);
        assert_eq!(missing.values["frame_rate"], "30");
        assert_eq!(missing.values.len(), BINDINGS.len());
        assert!(missing.path.ends_with("7952987A\\settings.ini") || missing.path.ends_with("7952987A/settings.ini"));
    }

    #[test]
    fn save_skips_unchanged_existing_keys_and_forces_frame_rate() {
        let temp = tempfile::tempdir().unwrap();
        let target = path(temp.path());
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(
            &target,
            "; top\r\nframe_rate = 60 ; old cap\r\nmotion_blur = off\r\n[picture]\r\n  draw_scale = 80% ; keep\r\n",
        )
        .unwrap();

        let mut values = defaults_values();
        // Mirror the normalized control values the frontend sends.
        values.insert("frame_rate".into(), "60".into());
        values.insert("draw_scale".into(), "80%".into());
        values.insert("motion_blur".into(), "off".into());
        values.insert("water_quality".into(), "high".into());

        let mut loaded_values = values.clone();
        loaded_values.insert("water_quality".into(), "low".into());

        let result = save(temp.path(), &values, &loaded_values).unwrap();
        assert_eq!(result.unchanged, 2, "motion_blur and draw_scale are already present and unchanged");
        assert_eq!(result.updated, BINDINGS.len() - 2);
        let backup = result.backup_path.expect("existing file is backed up");
        assert!(backup.contains("backups"));
        let text = fs::read_to_string(&target).unwrap();
        assert!(text.contains("; top\r\nframe_rate = 30 ; old cap\r\n"), "{text}");
        assert!(text.contains("motion_blur = off\r\n"), "{text}");
        assert!(text.contains("  draw_scale = 80% ; keep\r\n"), "{text}");
        assert!(text.contains("water_quality = high\r\n"), "{text}");
        assert!(text.contains("[untested]"), "{text}");
        assert!(!text.contains("\u{feff}"));

        let reloaded = load(temp.path()).unwrap();
        for (key, value) in &values {
            if key == "frame_rate" {
                continue;
            }
            assert_eq!(&reloaded.values[key], value, "{key}");
        }
        assert_eq!(reloaded.values["frame_rate"], "30");
        // Second save with the reloaded normalized values writes nothing new.
        let mut second_loaded = values.clone();
        second_loaded.insert("frame_rate".into(), "30".into());
        let second = save(temp.path(), &values, &second_loaded).unwrap();
        assert_eq!(second.updated, 0);
        assert_eq!(second.unchanged, BINDINGS.len());
        assert!(second.backup_path.is_some());
    }

    #[test]
    fn save_creates_all_keys_for_a_new_file_without_backup() {
        let temp = tempfile::tempdir().unwrap();
        let values = defaults_values();
        let loaded = values.clone();
        let result = save(temp.path(), &values, &loaded).unwrap();
        assert_eq!(result.updated, BINDINGS.len());
        assert_eq!(result.unchanged, 0);
        assert!(result.backup_path.is_none());

        let target = path(temp.path());
        let text = fs::read_to_string(&target).unwrap();
        assert!(text.starts_with("frame_rate = 30\r\nframe_generation = off\r\nframe_generator = xess\r\n"));
        assert!(text.contains("\r\n[picture]\r\nupscaler_sharpening = 0.6\r\ndraw_scale = 75%\r\ntexture_detail = 1 level down\r\n"));
        assert!(text.contains("\r\n[untested]\r\nlod_scale = 0.5\r\n"));
        assert!(!temp.path().join("7952987A").join("backups").exists());

        let reloaded = load(temp.path()).unwrap();
        assert!(reloaded.exists);
        for (key, value) in &values {
            assert_eq!(&reloaded.values[key], value, "{key}");
        }
    }

    #[test]
    fn save_rejects_unknown_keys_and_missing_values() {
        let temp = tempfile::tempdir().unwrap();
        let loaded = defaults_values();
        let mut values = defaults_values();
        values.insert("not_a_real_key".into(), "1".into());
        assert!(save(temp.path(), &values, &loaded).is_err());

        let mut missing = defaults_values();
        missing.remove("frame_rate");
        assert!(save(temp.path(), &missing, &loaded).is_err());
        assert!(!path(temp.path()).exists());
    }
}
