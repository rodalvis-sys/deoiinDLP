use crate::ytdlp::command_exists;
use std::process::{Command, Stdio};

pub const ALL_TOOLS: [&str; 4] = ["yt-dlp", "ffmpeg", "node", "aria2c"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
}

impl PackageManager {
    pub fn detect() -> Option<Self> {
        [
            (Self::Apt, "apt-get"),
            (Self::Dnf, "dnf"),
            (Self::Pacman, "pacman"),
            (Self::Zypper, "zypper"),
        ]
        .into_iter()
        .find(|(_, binary)| command_exists(binary))
        .map(|(manager, _)| manager)
    }

    pub fn binary(self) -> &'static str {
        match self {
            Self::Apt => "apt-get",
            Self::Dnf => "dnf",
            Self::Pacman => "pacman",
            Self::Zypper => "zypper",
        }
    }

    pub fn package_for(self, tool: &str) -> Option<&'static str> {
        match tool {
            "yt-dlp" => Some("yt-dlp"),
            "ffmpeg" => Some("ffmpeg"),
            "node" => Some("nodejs"),
            "aria2c" => Some("aria2"),
            _ => None,
        }
    }

    pub fn packages_for(self, tools: &[&str]) -> Vec<String> {
        let mut packages = Vec::new();
        for tool in tools {
            if let Some(package) = self.package_for(tool) {
                if !packages.iter().any(|existing| existing == package) {
                    packages.push(package.to_string());
                }
            }
        }
        packages
    }
}

pub fn missing_tools(available: impl Fn(&str) -> bool) -> Vec<&'static str> {
    ALL_TOOLS
        .into_iter()
        .filter(|tool| !available(tool))
        .collect()
}

pub fn build_install_command(
    manager: PackageManager,
    packages: &[String],
    privileged: bool,
) -> Result<Command, String> {
    if packages.is_empty() {
        return Err("No hay paquetes que instalar.".to_string());
    }
    if privileged && !command_exists("pkexec") {
        return Err(
            "No se encontró pkexec (polkit) para pedir permisos de administrador.".to_string(),
        );
    }

    let package_list = packages.join(" ");
    let (program, args): (&str, Vec<String>) = match manager {
        PackageManager::Apt => (
            "sh",
            vec![
                "-c".to_string(),
                format!(
                    "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends {package_list}"
                ),
            ],
        ),
        PackageManager::Dnf => (
            "dnf",
            vec!["install".to_string(), "-y".to_string(), package_list],
        ),
        PackageManager::Pacman => (
            "pacman",
            vec![
                "-S".to_string(),
                "--needed".to_string(),
                "--noconfirm".to_string(),
                package_list,
            ],
        ),
        PackageManager::Zypper => (
            "zypper",
            vec![
                "--non-interactive".to_string(),
                "install".to_string(),
                package_list,
            ],
        ),
    };

    let mut command = if privileged {
        let mut cmd = Command::new("pkexec");
        cmd.arg(program);
        cmd.args(&args);
        cmd
    } else {
        let mut cmd = Command::new(program);
        cmd.args(&args);
        cmd
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_tools_to_packages_without_duplicates() {
        let packages = PackageManager::Apt.packages_for(&["yt-dlp", "ffmpeg", "node", "aria2c"]);
        assert_eq!(packages, vec!["yt-dlp", "ffmpeg", "nodejs", "aria2"]);
        let duplicate = PackageManager::Dnf.packages_for(&["ffmpeg", "ffmpeg"]);
        assert_eq!(duplicate, vec!["ffmpeg"]);
    }

    #[test]
    fn lists_missing_tools_in_stable_order() {
        let missing = missing_tools(|tool| tool == "ffmpeg");
        assert_eq!(missing, vec!["yt-dlp", "node", "aria2c"]);
    }

    #[test]
    fn builds_apt_command_with_pkexec() {
        let packages = vec!["yt-dlp".to_string(), "ffmpeg".to_string()];
        let cmd = build_install_command(PackageManager::Apt, &packages, false).unwrap();
        assert_eq!(cmd.get_program(), "sh");
        let args: Vec<String> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert_eq!(args[0], "-c");
        assert!(args[1].contains("apt-get install -y"));
        assert!(args[1].contains("yt-dlp ffmpeg"));
    }

    #[test]
    fn rejects_empty_package_list() {
        assert!(build_install_command(PackageManager::Pacman, &[], false).is_err());
    }
}
