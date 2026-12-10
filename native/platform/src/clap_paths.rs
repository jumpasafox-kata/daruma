//! Where CLAP plugins live on each platform, and how a plugin path maps to the
//! binary that gets loaded.
//!
//! The directories are the ones `clap/entry.h` lists. In addition, every
//! platform reads `CLAP_PATH`, split with that platform's list separator (`;` on
//! Windows, `:` elsewhere), and each root is searched recursively for entries
//! ending in `.clap`.
//!
//! The platform is a parameter rather than a `cfg` in the functions that decide
//! paths, so a test on one OS can check the rules for all three.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// How far below a root the walk goes. Vendor folders nest two or three levels;
/// the bound stops a symlink loop.
pub const MAX_DEPTH: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

/// The platform this build runs on.
#[cfg(target_os = "macos")]
pub const HOST: Platform = Platform::MacOs;
#[cfg(windows)]
pub const HOST: Platform = Platform::Windows;
#[cfg(all(unix, not(target_os = "macos")))]
pub const HOST: Platform = Platform::Linux;

impl Platform {
    /// The character that separates entries in `CLAP_PATH` here.
    pub const fn list_separator(self) -> char {
        match self {
            Platform::Windows => ';',
            Platform::MacOs | Platform::Linux => ':',
        }
    }
}

/// The stock directories for one platform, from `clap/entry.h`, plus the
/// `/usr/local/lib/clap` folder some builders install bare files into.
///
/// `env` and `home` are parameters so the Windows rules can be tested on a Mac:
/// the real caller passes the process environment and the user's home.
pub fn stock_roots(
    platform: Platform,
    env: &dyn Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    match platform {
        Platform::MacOs => {
            out.push(PathBuf::from("/Library/Audio/Plug-Ins/CLAP"));
            out.push(PathBuf::from("/usr/local/lib/clap"));
            if let Some(home) = home {
                out.push(home.join("Library/Audio/Plug-Ins/CLAP"));
            }
        }
        Platform::Windows => {
            // All users, then the per-user alternative inside AppData.
            if let Some(common) = env("COMMONPROGRAMFILES") {
                out.push(PathBuf::from(common).join("CLAP"));
            }
            if let Some(local) = env("LOCALAPPDATA") {
                out.push(
                    PathBuf::from(local)
                        .join("Programs")
                        .join("Common")
                        .join("CLAP"),
                );
            }
        }
        Platform::Linux => {
            if let Some(home) = home {
                out.push(home.join(".clap"));
            }
            out.push(PathBuf::from("/usr/lib/clap"));
            out.push(PathBuf::from("/usr/local/lib/clap"));
            // Fedora and friends put 64-bit libraries here.
            out.push(PathBuf::from("/usr/lib64/clap"));
        }
    }
    out
}

/// Split a `CLAP_PATH` value with one platform's separator.
pub fn split_list(raw: &str, platform: Platform) -> Vec<PathBuf> {
    raw.split(platform.list_separator())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// `CLAP_PATH` entries, in the order they were written.
pub fn env_roots(platform: Platform, raw: Option<OsString>) -> Vec<PathBuf> {
    raw.map(|v| split_list(&v.to_string_lossy(), platform))
        .unwrap_or_default()
}

/// Every directory this machine scans, in order, without repeats.
pub fn roots() -> Vec<PathBuf> {
    let home = home_dir(HOST);
    roots_with(
        HOST,
        &|k| std::env::var_os(k),
        home.as_deref(),
        std::env::var_os("CLAP_PATH"),
    )
}

/// `roots()` with the platform, environment and `CLAP_PATH` given, so a test
/// can prove a root named twice is kept once.
pub fn roots_with(
    platform: Platform,
    env: &dyn Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
    clap_path: Option<OsString>,
) -> Vec<PathBuf> {
    let mut out = stock_roots(platform, env, home);
    out.extend(env_roots(platform, clap_path));
    dedupe(out)
}

/// Drop repeats while keeping the first position of each root. `Vec::dedup`
/// only removes neighbours, which is not the same list: a root named once in
/// the stock paths and again in `CLAP_PATH` is not adjacent.
fn dedupe(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    paths.into_iter().filter(|p| seen.insert(p.clone())).collect()
}

fn home_dir(platform: Platform) -> Option<PathBuf> {
    let key = match platform {
        Platform::Windows => "USERPROFILE",
        Platform::MacOs | Platform::Linux => "HOME",
    };
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

/// Whether a directory entry is a CLAP plugin: a file ending in `.clap`, or on
/// macOS a `.clap` bundle (also a directory with that extension).
pub fn is_plugin(path: &Path) -> bool {
    path.extension()
        .map(|ext| ext.eq_ignore_ascii_case("clap"))
        .unwrap_or(false)
}

/// Every `.clap` entry below these roots. A plugin is not searched inside: a
/// macOS bundle is one plugin, not a folder of them.
pub fn bundles(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        walk(root, 0, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_plugin(&path) {
            out.push(path);
        } else if path.is_dir() {
            walk(&path, depth + 1, out);
        }
    }
}

/// The loadable file inside a plugin path: the file itself on Windows and
/// Linux, or the dylib in `Contents/MacOS` inside a macOS bundle.
pub fn binary_in(plugin: &Path) -> Option<PathBuf> {
    if plugin.is_file() {
        return Some(plugin.to_path_buf());
    }
    let macos = plugin.join("Contents").join("MacOS");
    if let Ok(entries) = std::fs::read_dir(&macos) {
        if let Some(bin) = entries
            .flatten()
            .map(|e| e.path())
            .find(|p| p.is_file())
        {
            return Some(bin);
        }
    }
    // A bare directory named like a plugin, holding a library of the same name.
    let stem = plugin.file_stem()?;
    for ext in ["dll", "so", "dylib"] {
        let mut name = stem.to_os_string();
        name.push(".");
        name.push(ext);
        let candidate = plugin.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).map(OsString::from)
    }

    #[test]
    fn each_platform_uses_the_folders_the_spec_names() {
        let mac = stock_roots(
            Platform::MacOs,
            &env_of(&[]),
            Some(Path::new("/Users/me")),
        );
        assert_eq!(
            mac,
            vec![
                PathBuf::from("/Library/Audio/Plug-Ins/CLAP"),
                PathBuf::from("/usr/local/lib/clap"),
                PathBuf::from("/Users/me/Library/Audio/Plug-Ins/CLAP"),
            ]
        );

        let win = stock_roots(
            Platform::Windows,
            &env_of(&[
                ("COMMONPROGRAMFILES", "C:\\Program Files\\Common Files"),
                ("LOCALAPPDATA", "C:\\Users\\me\\AppData\\Local"),
            ]),
            Some(Path::new("C:\\Users\\me")),
        );
        assert_eq!(
            win,
            vec![
                PathBuf::from("C:\\Program Files\\Common Files").join("CLAP"),
                PathBuf::from("C:\\Users\\me\\AppData\\Local")
                    .join("Programs")
                    .join("Common")
                    .join("CLAP"),
            ]
        );

        let linux = stock_roots(
            Platform::Linux,
            &env_of(&[]),
            Some(Path::new("/home/me")),
        );
        assert_eq!(
            linux,
            vec![
                PathBuf::from("/home/me/.clap"),
                PathBuf::from("/usr/lib/clap"),
                PathBuf::from("/usr/local/lib/clap"),
                PathBuf::from("/usr/lib64/clap"),
            ]
        );
    }

    #[test]
    fn clap_path_splits_with_each_platforms_separator() {
        assert_eq!(
            split_list("/one:/two", Platform::Linux),
            vec![PathBuf::from("/one"), PathBuf::from("/two")]
        );
        assert_eq!(
            split_list("C:\\one;D:\\two", Platform::Windows),
            vec![PathBuf::from("C:\\one"), PathBuf::from("D:\\two")]
        );
        // A colon inside a Windows drive letter must not split it.
        assert_eq!(
            split_list("C:\\one", Platform::Windows),
            vec![PathBuf::from("C:\\one")]
        );
        assert!(split_list("", Platform::MacOs).is_empty());
        assert!(env_roots(Platform::MacOs, None).is_empty());
        assert_eq!(
            env_roots(Platform::MacOs, Some(OsString::from("/only"))),
            vec![PathBuf::from("/only")]
        );
    }

    #[test]
    fn is_plugin_ignores_case_and_rejects_other_extensions() {
        assert!(is_plugin(Path::new("/x/Thing.clap")));
        assert!(is_plugin(Path::new("/x/Thing.CLAP")));
        assert!(!is_plugin(Path::new("/x/Thing.cla")));
        assert!(!is_plugin(Path::new("/x/Thing.vst3")));
    }

    #[test]
    fn the_walk_finds_nested_plugins_and_stops_at_a_bundle() {
        let root = std::env::temp_dir().join(format!("daruma-paths-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Vendor")).unwrap();
        std::fs::create_dir_all(root.join("Deep/One/Two")).unwrap();
        std::fs::create_dir_all(root.join("Bundle.clap/Contents/MacOS")).unwrap();
        std::fs::write(root.join("Top.clap"), b"x").unwrap();
        std::fs::write(root.join("Vendor/Nested.clap"), b"x").unwrap();
        std::fs::write(root.join("Deep/One/Two/Deep.clap"), b"x").unwrap();
        std::fs::write(root.join("Bundle.clap/Contents/Info.plist"), b"x").unwrap();
        std::fs::write(root.join("Bundle.clap/Contents/MacOS/Bundle"), b"x").unwrap();
        std::fs::write(root.join("notes.txt"), b"x").unwrap();

        let found = bundles(&[root.clone()]);
        let names: Vec<String> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"Top.clap".to_string()));
        assert!(names.contains(&"Nested.clap".to_string()));
        assert!(names.contains(&"Deep.clap".to_string()));
        assert!(names.contains(&"Bundle.clap".to_string()));
        assert_eq!(
            names.iter().filter(|n| n.ends_with(".clap")).count(),
            4,
            "one entry per plugin, no entries from inside a bundle: {names:?}"
        );
        assert!(!found.iter().any(|p| p.ends_with("Info.plist")));

        // A macOS bundle resolves to its dylib; a plain file is its own binary.
        assert_eq!(
            binary_in(&root.join("Bundle.clap")),
            Some(root.join("Bundle.clap/Contents/MacOS/Bundle"))
        );
        assert_eq!(
            binary_in(&root.join("Top.clap")),
            Some(root.join("Top.clap"))
        );
        assert_eq!(binary_in(&root.join("notes.txt")), Some(root.join("notes.txt")));
        assert_eq!(binary_in(&root.join("Deep")), None);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_root_listed_twice_survives_once() {
        let roots = roots_with(
            Platform::MacOs,
            &env_of(&[]),
            Some(Path::new("/Users/me")),
            Some(OsString::from("/Library/Audio/Plug-Ins/CLAP:/only/once")),
        );
        let library = PathBuf::from("/Library/Audio/Plug-Ins/CLAP");
        assert_eq!(
            roots.iter().filter(|p| **p == library).count(),
            1,
            "the root appears once, not once per list: {roots:?}"
        );
        assert!(roots.contains(&PathBuf::from("/only/once")));
        // First position wins, so the stock order is unchanged.
        assert_eq!(roots[0], PathBuf::from("/Library/Audio/Plug-Ins/CLAP"));
    }

    #[test]
    fn the_host_roots_are_listed_once_each() {
        let roots = roots();
        let mut unique = roots.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), roots.len(), "duplicate root in {roots:?}");
        assert!(!roots.is_empty(), "every platform has at least one root");
    }
}
