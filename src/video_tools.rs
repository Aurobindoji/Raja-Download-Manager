use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use sha2::{Digest, Sha256};

pub fn yt_dlp_executable() -> PathBuf {
    let executable = if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    if let Ok(current_exe) = env::current_exe()
        && let Some(dir) = current_exe.parent()
    {
        let sibling = dir.join(executable);
        if sibling.is_file() {
            return sibling;
        }
    }
    if let Some(path) = find_in_path(executable) {
        return path;
    }

    #[cfg(windows)]
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        let local_app_data = PathBuf::from(local_app_data);
        let link = local_app_data
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join(executable);
        if link.is_file() {
            return link;
        }
        let package = local_app_data
            .join("Microsoft")
            .join("WinGet")
            .join("Packages")
            .join("yt-dlp.yt-dlp_Microsoft.Winget.Source_8wekyb3d8bbwe")
            .join(executable);
        if package.is_file() {
            return package;
        }
    }

    PathBuf::from(executable)
}

pub fn aria2c_executable() -> PathBuf {
    let executable = if cfg!(windows) {
        "aria2c.exe"
    } else {
        "aria2c"
    };
    if let Ok(current_exe) = env::current_exe()
        && let Some(dir) = current_exe.parent()
    {
        let sibling = dir.join(executable);
        if sibling.is_file() {
            return sibling;
        }
    }
    if let Some(path) = find_in_path(executable) {
        return path;
    }

    #[cfg(windows)]
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        let local_app_data = PathBuf::from(local_app_data);
        let link = local_app_data
            .join("Microsoft")
            .join("WinGet")
            .join("Links")
            .join(executable);
        if link.is_file() {
            return link;
        }
        let root = local_app_data
            .join("Microsoft")
            .join("WinGet")
            .join("Packages")
            .join("aria2.aria2_Microsoft.Winget.Source_8wekyb3d8bbwe");
        let direct = root.join(executable);
        if direct.is_file() {
            return direct;
        }
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let candidate = entry.path().join(executable);
                if candidate.is_file() {
                    return candidate;
                }
            }
        }
    }

    PathBuf::from(executable)
}

pub fn configure_video_tool_path(command: &mut Command) {
    let mut paths = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    #[cfg(windows)]
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        paths.extend(winget_tool_directories(Path::new(&local_app_data)));
    }
    if let Ok(path) = env::join_paths(paths) {
        command.env("PATH", path);
    }
    // yt-dlp is a Python program: force UTF-8 stdout so non-ASCII titles
    // (e.g. Hindi) in printed file paths are not mangled by the console code page.
    command.env("PYTHONIOENCODING", "utf-8");
    command.env("PYTHONUTF8", "1");
}

fn find_in_path(executable: &str) -> Option<PathBuf> {
    env::var_os("PATH")
        .into_iter()
        .flat_map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .map(|directory| directory.join(executable))
        .find(|path| path.is_file())
}

#[cfg(windows)]
fn winget_tool_directories(local_app_data: &Path) -> Vec<PathBuf> {
    let winget_root = local_app_data.join("Microsoft").join("WinGet");
    let packages = winget_root.join("Packages");
    let mut directories = Vec::new();
    let links = winget_root.join("Links");
    if links.is_dir() {
        directories.push(links);
    }
    for package in [
        "yt-dlp.yt-dlp_Microsoft.Winget.Source_8wekyb3d8bbwe",
        "DenoLand.Deno_Microsoft.Winget.Source_8wekyb3d8bbwe",
    ] {
        let directory = packages.join(package);
        if directory.is_dir() {
            directories.push(directory);
        }
    }
    if let Ok(package_entries) = std::fs::read_dir(&packages) {
        for package_entry in package_entries.flatten() {
            let name = package_entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !name.to_ascii_lowercase().contains("ffmpeg") {
                continue;
            }
            let root = package_entry.path();
            if root.join("ffmpeg.exe").is_file() {
                directories.push(root.clone());
            }
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                let bin = entry.path().join("bin");
                if bin.is_dir() {
                    directories.push(bin);
                }
            }
        }
    }
    directories
}

/// Video information older than this is not reused: the stream links inside
/// it expire after a few hours, so stay well inside that.
pub const VIDEO_INFO_MAX_AGE: Duration = Duration::from_secs(20 * 60);

/// Folder for the video information yt-dlp already produced while the browser
/// extension listed the available qualities (`%LOCALAPPDATA%\Raja\video-info`).
pub fn video_info_directory() -> io::Result<PathBuf> {
    let database = crate::app::default_database_path()?;
    let parent = database
        .parent()
        .ok_or_else(|| io::Error::other("Raja database path has no parent folder"))?;
    Ok(parent.join("video-info"))
}

/// File that holds the saved video information for `url`.
pub fn video_info_path(directory: &Path, url: &str) -> PathBuf {
    let digest = Sha256::digest(url.as_bytes());
    let name: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    directory.join(format!("{name}.json"))
}

/// Saves yt-dlp's `--dump-single-json` output for `url` so starting the
/// download can skip a second extraction. Written to a temporary file and
/// renamed, so a reader never sees half a file. Old entries are removed.
pub fn save_video_info(directory: &Path, url: &str, json: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let path = video_info_path(directory, url);
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, json)?;
    fs::rename(&temporary, &path)?;
    prune_video_info(directory, VIDEO_INFO_MAX_AGE * 6);
    Ok(path)
}

/// Saved video information for `url`, if it exists and is younger than
/// `max_age`.
pub fn fresh_video_info(directory: &Path, url: &str, max_age: Duration) -> Option<PathBuf> {
    let path = video_info_path(directory, url);
    let age = fs::metadata(&path)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .unwrap_or(Duration::ZERO);
    (age <= max_age).then_some(path)
}

fn prune_video_info(directory: &Path, older_than: Duration) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > older_than);
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalToolsStatus {
    pub yt_dlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub deno: Option<PathBuf>,
    pub aria2c: Option<PathBuf>,
}

impl ExternalToolsStatus {
    pub fn missing_winget_ids(&self) -> Vec<(&'static str, &'static str)> {
        let mut missing = Vec::new();
        if self.yt_dlp.is_none() {
            missing.push(("yt-dlp", "yt-dlp.yt-dlp"));
        }
        if self.ffmpeg.is_none() {
            missing.push(("FFmpeg", "Gyan.FFmpeg.Essentials"));
        }
        if self.deno.is_none() {
            missing.push(("Deno", "DenoLand.Deno"));
        }
        if self.aria2c.is_none() {
            missing.push(("aria2c", "aria2.aria2"));
        }
        missing
    }
}

pub fn detect_external_tools() -> ExternalToolsStatus {
    let yt_dlp = resolve_existing_tool(yt_dlp_executable());
    let aria2c = resolve_existing_tool(aria2c_executable());
    let ffmpeg = find_tool_across_dirs(if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    });
    let deno = find_tool_across_dirs(if cfg!(windows) { "deno.exe" } else { "deno" });
    ExternalToolsStatus {
        yt_dlp,
        ffmpeg,
        deno,
        aria2c,
    }
}

fn resolve_existing_tool(candidate: PathBuf) -> Option<PathBuf> {
    if candidate.is_file() {
        return Some(candidate);
    }
    candidate
        .to_str()
        .and_then(find_in_path)
        .filter(|path| path.is_file())
}

fn find_tool_across_dirs(executable: &str) -> Option<PathBuf> {
    if let Ok(current_exe) = env::current_exe()
        && let Some(dir) = current_exe.parent()
    {
        let sibling = dir.join(executable);
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    if let Some(path) = find_in_path(executable) {
        return Some(path);
    }
    #[cfg(windows)]
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        for dir in winget_tool_directories(Path::new(&local_app_data)) {
            let candidate = dir.join(executable);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Picks a non-colliding sibling folder `<stem>/` (or `<stem> (2)/`, ...) for
/// auto-extracting a `.zip` archive without overwriting existing files.
pub fn unique_extract_directory(archive_path: &Path) -> PathBuf {
    let parent = archive_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("extracted");
    let first = parent.join(stem);
    if !first.exists() {
        return first;
    }
    for index in 2..=999 {
        let candidate = parent.join(format!("{stem} ({index})"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!("{stem}-extracted"))
}

/// Extracts a `.zip` archive into a newly created sibling folder using the
/// system `tar` utility (ships built-in on Windows 10/11 and Unix).
pub fn extract_zip_archive(archive_path: &Path) -> Result<PathBuf, String> {
    if !archive_path.is_file() {
        return Err(format!(
            "Archive file not found: {}",
            archive_path.display()
        ));
    }
    let destination = unique_extract_directory(archive_path);
    fs::create_dir_all(&destination)
        .map_err(|error| format!("Could not create extract folder: {error}"))?;
    let tar_bin = if cfg!(windows) { "tar.exe" } else { "tar" };
    let mut command = Command::new(tar_bin);
    command
        .arg("-xf")
        .arg(archive_path)
        .arg("-C")
        .arg(&destination);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command
        .output()
        .map_err(|error| format!("Could not start archive extractor: {error}"))?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&destination);
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            format!("Archive extraction failed ({}).", output.status)
        } else {
            format!("Archive extraction failed: {detail}")
        });
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::configure_video_tool_path;
    use std::process::Command;

    #[test]
    fn configures_child_processes_with_an_explicit_path() {
        let mut command = Command::new("yt-dlp");
        configure_video_tool_path(&mut command);
        assert!(
            command.get_envs().any(|(key, value)| {
                key == "PATH" && value.is_some_and(|path| !path.is_empty())
            })
        );
    }

    #[test]
    fn saved_video_info_is_found_only_for_the_same_url_while_fresh() {
        let directory =
            std::env::temp_dir().join(format!("raja-video-info-test-{}", std::process::id()));
        let url = "https://www.youtube.com/watch?v=abc";
        let saved = super::save_video_info(&directory, url, b"{\"id\":\"abc\"}").unwrap();
        assert_eq!(std::fs::read(&saved).unwrap(), b"{\"id\":\"abc\"}");
        assert_eq!(
            super::fresh_video_info(&directory, url, super::VIDEO_INFO_MAX_AGE),
            Some(saved.clone())
        );
        assert_eq!(
            super::fresh_video_info(
                &directory,
                "https://www.youtube.com/watch?v=other",
                super::VIDEO_INFO_MAX_AGE
            ),
            None
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(
            super::fresh_video_info(&directory, url, std::time::Duration::from_millis(1)),
            None
        );
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[cfg(windows)]
    #[test]
    fn finds_winget_links_and_ffmpeg_essentials_directories() {
        let root =
            std::env::temp_dir().join(format!("raja-winget-dirs-test-{}", std::process::id()));
        let links = root.join("Microsoft").join("WinGet").join("Links");
        let ffmpeg_bin = root
            .join("Microsoft")
            .join("WinGet")
            .join("Packages")
            .join("Gyan.FFmpeg.Essentials_Microsoft.Winget.Source_8wekyb3d8bbwe")
            .join("ffmpeg-7.1-essentials_build")
            .join("bin");
        std::fs::create_dir_all(&links).unwrap();
        std::fs::create_dir_all(&ffmpeg_bin).unwrap();

        let found = super::winget_tool_directories(&root);
        assert!(found.contains(&links));
        assert!(found.contains(&ffmpeg_bin));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn unique_extract_directory_avoids_existing_folders() {
        let root = std::env::temp_dir().join(format!("raja-extract-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("bundle.zip");
        let first = super::unique_extract_directory(&archive);
        assert_eq!(first, root.join("bundle"));
        std::fs::create_dir_all(&first).unwrap();
        let second = super::unique_extract_directory(&archive);
        assert_eq!(second, root.join("bundle (2)"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_winget_ids_lists_only_absent_tools() {
        let status = super::ExternalToolsStatus {
            yt_dlp: Some(std::path::PathBuf::from("yt-dlp.exe")),
            ffmpeg: None,
            deno: Some(std::path::PathBuf::from("deno.exe")),
            aria2c: None,
        };
        let ids: Vec<&str> = status
            .missing_winget_ids()
            .into_iter()
            .map(|(_, id)| id)
            .collect();
        assert_eq!(ids, vec!["Gyan.FFmpeg.Essentials", "aria2.aria2"]);
    }
}
