use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ThemeCompileError {
    #[error("failed to read theme file {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to parse TOML in {path}: {msg}")]
    Parse { path: PathBuf, msg: String },
    #[error("unknown character preset '{0}' in theme config")]
    UnknownCharacter(String),
    #[error("failed to write artifact {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct ThemeManifest {
    pub meta: MetaSection,
    #[serde(default)]
    pub fonts: FontsSection,
    pub characters: BTreeMap<String, CharacterPreset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MetaSection {
    pub schema: String,
    pub default_character: String,
    #[serde(default = "default_generated_dir")]
    pub generated_dir: String,
    #[serde(default = "default_budget_ms")]
    pub hot_switch_budget_ms: u64,
}

fn default_generated_dir() -> String {
    "~/.cache/p3r-rice/generated".to_string()
}

fn default_budget_ms() -> u64 {
    300
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FontsSection {
    #[serde(default)]
    pub display: Vec<String>,
    #[serde(default)]
    pub ui: Vec<String>,
    #[serde(default)]
    pub code: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharacterPreset {
    pub id: String,
    pub label: String,
    pub f_camp_mode: bool,
    pub shell: ShellPalette,
    pub ink: InkPalette,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShellPalette {
    pub primary: String,
    pub highlight: String,
    pub deep_bg: String,
    pub secondary_solid: String,
    pub water_light_a: String,
    pub water_light_b: String,
    pub grad_a: String,
    pub grad_b: String,
    pub outline_ink: String,
    pub cursor_fill: String,
    pub cursor_text: String,
    pub text_primary: String,
    pub text_muted: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InkPalette {
    pub bg: String,
    pub bg_elevated: String,
    pub bg_selection: String,
    pub border: String,
    pub fg: String,
    pub fg_muted: String,
    pub accent: String,
    pub accent_alt: String,
    pub warning: String,
    pub danger: String,
    pub success: String,
}

#[derive(Debug, Clone)]
pub struct CompileReport {
    pub character: String,
    pub out_dir: PathBuf,
    pub files_written: Vec<PathBuf>,
    pub elapsed_ms: f64,
}

pub fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(raw)
}

pub fn load_manifest(path: &Path) -> Result<ThemeManifest, ThemeCompileError> {
    let text = fs::read_to_string(path).map_err(|source| ThemeCompileError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    toml::from_str(&text).map_err(|e| ThemeCompileError::Parse {
        path: path.to_path_buf(),
        msg: e.to_string(),
    })
}

pub fn compile_all_targets(
    theme_path: &Path,
    character_override: Option<&str>,
    out_dir_override: Option<&Path>,
    trigger_reload: bool,
) -> Result<CompileReport, ThemeCompileError> {
    let t0 = Instant::now();
    let manifest = load_manifest(theme_path)?;
    let char_key = character_override.unwrap_or(&manifest.meta.default_character);
    let preset = manifest
        .characters
        .get(char_key)
        .ok_or_else(|| ThemeCompileError::UnknownCharacter(char_key.to_string()))?;

    let out_dir = out_dir_override
        .map(Path::to_path_buf)
        .unwrap_or_else(|| expand_tilde(&manifest.meta.generated_dir));
    fs::create_dir_all(&out_dir).map_err(|source| ThemeCompileError::Write {
        path: out_dir.clone(),
        source,
    })?;

    let artifacts = build_target_files(preset, &manifest.fonts);
    let mut written = Vec::with_capacity(artifacts.len());

    for (rel, content) in artifacts {
        let target_path = out_dir.join(&rel);
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).map_err(|source| ThemeCompileError::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let tmp_path = target_path.with_extension("tmp");
        fs::write(&tmp_path, content.as_bytes()).map_err(|source| ThemeCompileError::Write {
            path: tmp_path.clone(),
            source,
        })?;
        fs::rename(&tmp_path, &target_path).map_err(|source| ThemeCompileError::Write {
            path: target_path.clone(),
            source,
        })?;
        written.push(target_path);
    }

    if trigger_reload {
        reload_live_targets();
    }

    Ok(CompileReport {
        character: char_key.to_string(),
        out_dir,
        files_written: written,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
    })
}

fn reload_live_targets() {
    if std::env::var_os("NIRI_SOCKET").is_some() {
        let _ = Command::new("niri")
            .args(["msg", "action", "load-config-file"])
            .status();
    }
    let _ = Command::new("makoctl").arg("reload").status();
    let _ = Command::new("pkill").args(["-USR2", "ghostty"]).status();
}

fn build_target_files(preset: &CharacterPreset, fonts: &FontsSection) -> Vec<(&'static str, String)> {
    let sh = &preset.shell;
    let ink = &preset.ink;
    let ui_font = fonts
        .ui
        .first()
        .map(String::as_str)
        .unwrap_or("Be Vietnam Pro");
    let code_font = fonts
        .code
        .first()
        .map(String::as_str)
        .unwrap_or("JetBrains Mono");

    let shell_toml = format!(
        "# Generated by p3r-theme ({label})\ncharacter_id = \"{id}\"\nlabel = \"{label}\"\nf_camp_mode = {fc}\nprimary = \"{pri}\"\nhighlight = \"{hi}\"\ndeep_bg = \"{dbg}\"\nsecondary_solid = \"{ss}\"\n",
        label = preset.label,
        id = preset.id,
        fc = preset.f_camp_mode,
        pri = sh.primary,
        hi = sh.highlight,
        dbg = sh.deep_bg,
        ss = sh.secondary_solid,
    );

    let niri_colors = format!(
        "// Generated by p3r-theme ({label})\nlayout {{\n    focus-ring {{\n        width 2\n        active-gradient from=\"{hi}\" to=\"{pri}\" angle=135\n        inactive-color \"{border}\"\n    }}\n    border {{\n        off\n    }}\n    shadow {{\n        on\n        softness 22\n        spread 3\n        offset x=0 y=6\n        color \"#02081499\"\n    }}\n}}\n",
        label = preset.label,
        hi = sh.highlight,
        pri = sh.primary,
        border = ink.border,
    );

    let mako_cfg = format!(
        "# Generated by p3r-theme ({label})\nfont={ui_font} 10.5\nbackground-color={bg}EB\ntext-color={fg}\nborder-color={hi}\nborder-size=2\nborder-radius=0\npadding=14,18\nmargin=168,20,18,18\ndefault-timeout=5000\nanchor=top-right\nlayer=overlay\n\n[urgency=high]\nborder-color={danger}\ndefault-timeout=0\n",
        label = preset.label,
        ui_font = ui_font,
        bg = ink.bg_elevated,
        fg = ink.fg,
        hi = sh.highlight,
        danger = ink.danger,
    );

    let ghostty_theme = format!(
        "# Generated by p3r-theme ({label})\nfont-family = {code_font}\nfont-size = 11.5\nbackground = {bg}\nforeground = {fg}\ncursor-color = {hi}\ncursor-text = {ct}\nselection-background = {sel}\nselection-foreground = {fg}\nbackground-opacity = 0.92\nwindow-padding-x = 14\nwindow-padding-y = 12\n\npalette = 0={dbg}\npalette = 1={danger}\npalette = 2={success}\npalette = 3={warning}\npalette = 4={pri}\npalette = 5=#9B6BFF\npalette = 6={hi}\npalette = 7={fg}\npalette = 8={muted}\npalette = 9=#FF7D92\npalette = 10=#6EE7B7\npalette = 11=#FDE047\npalette = 12={accent}\npalette = 13=#C4B5FD\npalette = 14={accent_alt}\npalette = 15=#FFFFFF\n",
        label = preset.label,
        code_font = code_font,
        bg = ink.bg,
        fg = ink.fg,
        hi = sh.highlight,
        ct = sh.cursor_text,
        sel = ink.bg_selection,
        dbg = sh.deep_bg,
        danger = ink.danger,
        success = ink.success,
        warning = ink.warning,
        pri = sh.primary,
        muted = ink.fg_muted,
        accent = ink.accent,
        accent_alt = ink.accent_alt,
    );

    let fish_theme = format!(
        "# Generated by p3r-theme ({label}) - Zero-Leakage P3R_RICE=1 gated\nif set -q P3R_RICE\n    set -g fish_color_normal {fg}\n    set -g fish_color_command {hi}\n    set -g fish_color_keyword {pri}\n    set -g fish_color_quote {warning}\n    set -g fish_color_redirection {accent_alt}\n    set -g fish_color_end {muted}\n    set -g fish_color_error {danger}\n    set -g fish_color_param {fg}\n    set -g fish_color_comment {muted}\n    set -g fish_color_selection --background={sel}\n    set -g fish_color_autosuggestion {muted}\n    set -g fish_pager_color_completion {fg}\n    set -g fish_pager_color_prefix {hi}\nend\n",
        label = preset.label,
        fg = ink.fg.trim_start_matches('#'),
        hi = sh.highlight.trim_start_matches('#'),
        pri = sh.primary.trim_start_matches('#'),
        warning = ink.warning.trim_start_matches('#'),
        accent_alt = ink.accent_alt.trim_start_matches('#'),
        muted = ink.fg_muted.trim_start_matches('#'),
        danger = ink.danger.trim_start_matches('#'),
        sel = ink.bg_selection.trim_start_matches('#'),
    );

    let btop_theme = format!(
        "# Generated by p3r-theme ({label})\ntheme[main_bg]=\"{bg}\"\ntheme[main_fg]=\"{fg}\"\ntheme[title]=\"{hi}\"\ntheme[hi_fg]=\"{hi}\"\ntheme[selected_bg]=\"{sel}\"\ntheme[selected_fg]=\"{fg}\"\ntheme[inactive_fg]=\"{muted}\"\ntheme[graph_text]=\"{muted}\"\ntheme[meter_bg]=\"{border}\"\ntheme[proc_misc]=\"{accent}\"\ntheme[cpu_box]=\"{pri}\"\ntheme[mem_box]=\"{accent}\"\ntheme[net_box]=\"{hi}\"\ntheme[proc_box]=\"{border}\"\ntheme[div_line]=\"{border}\"\ntheme[cpu_start]=\"{pri}\"\ntheme[cpu_mid]=\"{accent}\"\ntheme[cpu_end]=\"{hi}\"\ntheme[mem_start]=\"{pri}\"\ntheme[mem_mid]=\"{accent_alt}\"\ntheme[mem_end]=\"{success}\"\ntheme[download_start]=\"{pri}\"\ntheme[download_end]=\"{hi}\"\ntheme[upload_start]=\"{warning}\"\ntheme[upload_end]=\"{danger}\"\n",
        label = preset.label,
        bg = ink.bg,
        fg = ink.fg,
        hi = sh.highlight,
        sel = ink.bg_selection,
        muted = ink.fg_muted,
        border = ink.border,
        accent = ink.accent,
        pri = sh.primary,
        accent_alt = ink.accent_alt,
        success = ink.success,
        warning = ink.warning,
        danger = ink.danger,
    );

    let fastfetch_json = format!(
        "{{\n  \"$schema\": \"https://github.com/fastfetch-cli/fastfetch/raw/dev/doc/json_schema.json\",\n  \"logo\": {{\n    \"type\": \"small\",\n    \"color\": {{ \"1\": \"cyan\", \"2\": \"blue\" }}\n  }},\n  \"display\": {{\n    \"separator\": \" // \",\n    \"color\": {{ \"keys\": \"cyan\", \"title\": \"bright_blue\" }}\n  }},\n  \"modules\": [\n    \"title\",\n    \"separator\",\n    \"os\",\n    \"kernel\",\n    \"wm\",\n    \"shell\",\n    \"terminal\",\n    \"cpu\",\n    \"gpu\",\n    \"memory\",\n    \"colors\"\n  ]\n}}\n"
    );

    let yazi_theme = format!(
        "# Generated by p3r-theme ({label})\n[mgr]\ncwd = {{ fg = \"{hi}\", bold = true }}\nhovered = {{ fg = \"{ct}\", bg = \"{hi}\", bold = true }}\npreview_hovered = {{ underline = true }}\nfind_keyword = {{ fg = \"{warning}\", bold = true }}\nborder_symbol = \"│\"\nborder_style = {{ fg = \"{border}\" }}\n\n[status]\noverall = {{ fg = \"{fg}\", bg = \"{bg_el}\" }}\nprogress_label = {{ fg = \"{hi}\", bold = true }}\n",
        label = preset.label,
        hi = sh.highlight,
        ct = sh.cursor_text,
        warning = ink.warning,
        border = ink.border,
        fg = ink.fg,
        bg_el = ink.bg_elevated,
    );

    let gtk_css = format!(
        "/* Generated by p3r-theme ({label}) */\n@define-color accent_bg_color {pri};\n@define-color accent_fg_color {ct};\n@define-color accent_color {hi};\n@define-color window_bg_color {bg};\n@define-color window_fg_color {fg};\n@define-color view_bg_color {bg_el};\n@define-color view_fg_color {fg};\n@define-color headerbar_bg_color {dbg};\n@define-color headerbar_fg_color {fg};\n@define-color card_bg_color {bg_el};\n@define-color card_fg_color {fg};\n@define-color border_color {border};\n",
        label = preset.label,
        pri = sh.primary,
        ct = sh.cursor_text,
        hi = sh.highlight,
        bg = ink.bg,
        fg = ink.fg,
        bg_el = ink.bg_elevated,
        dbg = sh.deep_bg,
        border = ink.border,
    );

    let gtk_index_theme = "[Desktop Entry]\nType=X-GNOME-Metatheme\nName=P3R-Reload\nComment=Persona 3 Reload Midnight Ink GTK theme\nEncoding=UTF-8\n\n[X-GNOME-Metatheme]\nGtkTheme=P3R-Reload\n".to_string();

    let nvim_lua = format!(
        "-- Generated by p3r-theme ({label})\nreturn {{\n  bg = \"{bg}\",\n  bg_elevated = \"{bg_el}\",\n  bg_selection = \"{sel}\",\n  border = \"{border}\",\n  fg = \"{fg}\",\n  fg_muted = \"{muted}\",\n  primary = \"{pri}\",\n  highlight = \"{hi}\",\n  accent = \"{accent}\",\n  warning = \"{warning}\",\n  danger = \"{danger}\",\n  success = \"{success}\",\n}}\n",
        label = preset.label,
        bg = ink.bg,
        bg_el = ink.bg_elevated,
        sel = ink.bg_selection,
        border = ink.border,
        fg = ink.fg,
        muted = ink.fg_muted,
        pri = sh.primary,
        hi = sh.highlight,
        accent = ink.accent,
        warning = ink.warning,
        danger = ink.danger,
        success = ink.success,
    );

    let vscode_json = format!(
        "{{\n  \"name\": \"P3R Midnight Ink ({label})\",\n  \"type\": \"dark\",\n  \"colors\": {{\n    \"editor.background\": \"{bg}\",\n    \"editor.foreground\": \"{fg}\",\n    \"editor.selectionBackground\": \"{sel}\",\n    \"activityBar.background\": \"{dbg}\",\n    \"sideBar.background\": \"{bg_el}\",\n    \"focusBorder\": \"{hi}\",\n    \"button.background\": \"{pri}\",\n    \"statusBar.background\": \"{dbg}\"\n  }}\n}}\n",
        label = preset.label,
        bg = ink.bg,
        fg = ink.fg,
        sel = ink.bg_selection,
        dbg = sh.deep_bg,
        bg_el = ink.bg_elevated,
        hi = sh.highlight,
        pri = sh.primary,
    );

    let zen_css = format!(
        "/* Generated by p3r-theme ({label}) */\n:root {{\n  --p3r-bg: {bg};\n  --p3r-bg-elevated: {bg_el};\n  --p3r-fg: {fg};\n  --p3r-primary: {pri};\n  --p3r-highlight: {hi};\n  --p3r-border: {border};\n  --zen-colors-primary: {pri};\n  --zen-colors-secondary: {bg_el};\n  --zen-colors-border: {border};\n}}\n",
        label = preset.label,
        bg = ink.bg,
        bg_el = ink.bg_elevated,
        fg = ink.fg,
        pri = sh.primary,
        hi = sh.highlight,
        border = ink.border,
    );

    vec![
        ("p3r-shell-theme.toml", shell_toml),
        ("niri/colors.kdl", niri_colors),
        ("mako/config", mako_cfg),
        ("ghostty/theme", ghostty_theme),
        ("fish/p3r-theme.fish", fish_theme),
        ("btop/p3r.theme", btop_theme),
        ("fastfetch/config.jsonc", fastfetch_json),
        ("yazi/theme.toml", yazi_theme),
        ("gtk/P3R-Reload/gtk-4.0/gtk.css", gtk_css.clone()),
        ("gtk/P3R-Reload/gtk-3.0/gtk.css", gtk_css),
        ("gtk/P3R-Reload/index.theme", gtk_index_theme),
        ("nvim/p3r-palette.lua", nvim_lua),
        ("vscode/p3r-color-theme.json", vscode_json),
        ("zen/chrome/p3r-tokens.css", zen_css),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_all_twelve_targets_under_hot_switch_budget() {
        let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let theme_path = manifest_dir.join("../../themes/p3r-theme.toml");
        let tmp_out = std::env::temp_dir().join(format!("p3r-theme-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp_out);

        let report = compile_all_targets(&theme_path, Some("makoto"), Some(&tmp_out), false)
            .expect("compile_all_targets failed");
        assert_eq!(report.character, "makoto");
        assert!(report.elapsed_ms < 300.0, "compile took {:.2}ms", report.elapsed_ms);

        for expected in [
            "p3r-shell-theme.toml",
            "niri/colors.kdl",
            "mako/config",
            "ghostty/theme",
            "fish/p3r-theme.fish",
            "btop/p3r.theme",
            "fastfetch/config.jsonc",
            "yazi/theme.toml",
            "gtk/P3R-Reload/gtk-4.0/gtk.css",
            "nvim/p3r-palette.lua",
            "vscode/p3r-color-theme.json",
            "zen/chrome/p3r-tokens.css",
        ] {
            let p = tmp_out.join(expected);
            assert!(p.is_file(), "missing generated target: {}", p.display());
        }

        let fish_content = fs::read_to_string(tmp_out.join("fish/p3r-theme.fish")).unwrap();
        assert!(fish_content.contains("if set -q P3R_RICE"));

        let _ = fs::remove_dir_all(&tmp_out);
    }
}
