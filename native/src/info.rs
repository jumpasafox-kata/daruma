//! Types the app and every plugin format share.
//!
//! They used to live in `au.rs`, which only exists on macOS. The scan list and
//! the parameter sheet are not macOS-specific, so a Windows build needs them
//! without an Audio Unit layer around them.

/// One scanned plugin, as the app's browser shows it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub format: String,
    pub vendor: String,
    /// An effect: it can be an insert in a chain, but cannot play notes.
    #[serde(default)]
    pub effect: bool,
    /// The plugin's editor crashes inside the plugin itself; the host refuses
    /// that editor and the pickers do not offer the plugin. Set by the VST3
    /// scanner for Reason's bundle.
    #[serde(default)]
    pub editor_unsafe: bool,
}

/// One parameter, as the app needs it: the id to set, the name to show, the
/// range to draw a slider over, and where it stands now. A plugin whose editor
/// cannot be embedded is still playable through these.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AuParameter {
    pub id: u32,
    pub name: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub value: f32,
    pub writable: bool,
    /// Values land on integers. CLAP's `PARAM_IS_STEPPED` is the only format
    /// that publishes this; AU and VST3 leave it false.
    #[serde(default)]
    pub stepped: bool,
}
