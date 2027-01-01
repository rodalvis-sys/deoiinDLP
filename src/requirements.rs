use crate::ytdlp::{YtDlpOrigin, command_exists, resolve_yt_dlp};
use std::process::{Command, Stdio};

pub const ALL_TOOLS: [&str; 5] = ["yt-dlp", "ffmpeg", "ffprobe", "node", "aria2c"];

pub fn module_dist_name(module: &str) -> Option<&'static str> {
    match module {
        "mutagen" => Some("mutagen"),
        "secretstorage" => Some("secretstorage"),
        "certifi" => Some("certifi"),
        "websockets" => Some("websockets"),
        "brotli" => Some("brotli"),
        "Cryptodome" => Some("pycryptodomex"),
        "requests" => Some("requests"),
        "urllib3" => Some("urllib3"),
        "yt_dlp_ejs" => Some("yt-dlp-ejs"),
        _ => None,
    }
}

pub fn module_system_package(module: &str) -> Option<&'static str> {
    match module {
        "mutagen" => Some("python3-mutagen"),
        "secretstorage" => Some("python3-secretstorage"),
        "certifi" => Some("python3-certifi"),
        "websockets" => Some("python3-websockets"),
        "brotli" => Some("python3-brotli"),
        "Cryptodome" => Some("python3-pycryptodome"),
        "requests" => Some("python3-requests"),
        "urllib3" => Some("python3-urllib3"),
        _ => None,
    }
}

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
            "ffprobe" => Some("ffmpeg"),
            "node" => Some("nodejs"),
            "aria2c" => Some("aria2"),
            module if matches!(self, Self::Pacman) => match module {
                "mutagen" => Some("python-mutagen"),
                "secretstorage" => Some("python-secretstorage"),
                "certifi" => Some("python-certifi"),
                "websockets" => Some("python-websockets"),
                "brotli" => Some("python-brotli"),
                "Cryptodome" => Some("python-pycryptodome"),
                "requests" => Some("python-requests"),
                "urllib3" => Some("python-urllib3"),
                _ => None,
            },
            module => module_system_package(module),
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
    let (program, mut args): (&str, Vec<String>) = match manager {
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
            ["install", "-y"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        PackageManager::Pacman => (
            "pacman",
            ["-S", "--needed", "--noconfirm"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        PackageManager::Zypper => (
            "zypper",
            ["--non-interactive", "install"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
    };
    if manager != PackageManager::Apt {
        args.extend(packages.iter().cloned());
    }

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

pub fn build_pipx_inject_command(modules: &[&str]) -> Result<Command, String> {
    if modules.is_empty() {
        return Err("No hay módulos Python que instalar.".to_string());
    }
    if !command_exists("pipx") {
        return Err(
            "No se encontró pipx para instalar los módulos de yt-dlp. Instala pipx o usa el yt-dlp del sistema con los paquetes python3-mutagen y python3-secretstorage.".to_string(),
        );
    }
    let mut dists: Vec<&'static str> = Vec::new();
    for module in modules {
        let dist = module_dist_name(module)
            .ok_or_else(|| format!("No se conoce el paquete Python para el módulo {module}."))?;
        if !dists.contains(&dist) {
            dists.push(dist);
        }
    }
    let mut cmd = Command::new("pipx");
    cmd.arg("inject").arg("yt-dlp").args(dists);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(cmd)
}

pub fn build_system_update_command(
    manager: PackageManager,
    privileged: bool,
) -> Result<Command, String> {
    if privileged && !command_exists("pkexec") {
        return Err(
            "No se encontró pkexec (polkit) para pedir permisos de administrador.".to_string(),
        );
    }
    let (program, args): (&str, Vec<String>) = match manager {
        PackageManager::Apt => (
            "sh",
            vec![
                "-c".to_string(),
                "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --only-upgrade yt-dlp".to_string(),
            ],
        ),
        PackageManager::Dnf => (
            "dnf",
            ["upgrade", "-y", "yt-dlp"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        PackageManager::Pacman => (
            "pacman",
            ["-S", "--noconfirm", "yt-dlp"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ),
        PackageManager::Zypper => (
            "zypper",
            ["--non-interactive", "update", "yt-dlp"]
                .into_iter()
                .map(str::to_string)
                .collect(),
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

pub fn build_update_ytdlp_command(
    origin: YtDlpOrigin,
    privileged: bool,
) -> Result<Command, String> {
    match origin {
        YtDlpOrigin::Pipx => {
            if !command_exists("pipx") {
                return Err(
                    "No se encontró pipx para actualizar yt-dlp. Instala pipx o actualiza yt-dlp manualmente.".to_string(),
                );
            }
            let mut cmd = Command::new("pipx");
            cmd.args(["upgrade", "yt-dlp"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            Ok(cmd)
        }
        YtDlpOrigin::Standalone => {
            let executable = resolve_yt_dlp();
            if !executable.is_file() {
                return Err(
                    "No se encontró el ejecutable de yt-dlp para actualizarlo.".to_string(),
                );
            }
            let mut cmd = Command::new(executable);
            cmd.arg("-U")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            Ok(cmd)
        }
        YtDlpOrigin::System => {
            let manager = PackageManager::detect().ok_or_else(|| {
                "No se detectó el gestor de paquetes para actualizar yt-dlp. Actualízalo manualmente con el gestor del sistema.".to_string()
            })?;
            build_system_update_command(manager, privileged)
        }
        YtDlpOrigin::Unknown => Err(
            "No se pudo determinar cómo se instaló yt-dlp. Actualízalo manualmente con `pipx upgrade yt-dlp` o con el gestor de paquetes del sistema, o reinstálalo con pipx.".to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_tools_to_packages_without_duplicates() {
        let packages = PackageManager::Apt
            .packages_for(&["yt-dlp", "ffmpeg", "ffprobe", "node", "aria2c"]);
        assert_eq!(packages, vec!["yt-dlp", "ffmpeg", "nodejs", "aria2"]);
        let duplicate = PackageManager::Dnf.packages_for(&["ffmpeg", "ffmpeg"]);
        assert_eq!(duplicate, vec!["ffmpeg"]);
        let modules = PackageManager::Apt
            .packages_for(&["mutagen", "secretstorage", "Cryptodome", "yt_dlp_ejs"]);
        assert_eq!(
            modules,
            vec![
                "python3-mutagen",
                "python3-secretstorage",
                "python3-pycryptodome"
            ]
        );
    }

    #[test]
    fn lists_missing_tools_in_stable_order() {
        let missing = missing_tools(|tool| tool == "ffmpeg" || tool == "ffprobe");
        assert_eq!(missing, vec!["yt-dlp", "node", "aria2c"]);
    }

    #[test]
    fn passes_each_package_as_a_separate_argument() {
        let packages = vec!["yt-dlp".to_string(), "ffmpeg".to_string()];
        for manager in [
            PackageManager::Dnf,
            PackageManager::Pacman,
            PackageManager::Zypper,
        ] {
            let cmd = build_install_command(manager, &packages, false).unwrap();
            let args: Vec<String> = cmd
                .get_args()
                .map(|arg| arg.to_string_lossy().to_string())
                .collect();
            assert!(args.contains(&"yt-dlp".to_string()), "{args:?}");
            assert!(args.contains(&"ffmpeg".to_string()), "{args:?}");
            assert!(!args.iter().any(|arg| arg == "yt-dlp ffmpeg"), "{args:?}");
        }
    }

    #[test]
    fn builds_pipx_inject_command_for_modules() {
        if !command_exists("pipx") {
            return;
        }
        let cmd = build_pipx_inject_command(&["mutagen", "Cryptodome"]).unwrap();
        assert_eq!(cmd.get_program(), "pipx");
        let args: Vec<String> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert_eq!(args, vec!["inject", "yt-dlp", "mutagen", "pycryptodomex"]);
        assert!(build_pipx_inject_command(&["desconocido"]).is_err());
        assert!(build_pipx_inject_command(&[]).is_err());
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

    #[test]
    fn builds_pipx_update_command() {
        if !command_exists("pipx") {
            return;
        }
        let cmd = build_update_ytdlp_command(YtDlpOrigin::Pipx, false).unwrap();
        assert_eq!(cmd.get_program(), "pipx");
        let args: Vec<String> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert_eq!(args, vec!["upgrade", "yt-dlp"]);
    }

    #[test]
    fn builds_standalone_update_command() {
        if !resolve_yt_dlp().is_file() {
            return;
        }
        let cmd = build_update_ytdlp_command(YtDlpOrigin::Standalone, false).unwrap();
        let args: Vec<String> = cmd
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert_eq!(args, vec!["-U"]);
    }

    #[test]
    fn builds_system_update_command_for_each_manager() {
        for manager in [
            PackageManager::Apt,
            PackageManager::Dnf,
            PackageManager::Pacman,
            PackageManager::Zypper,
        ] {
            let cmd = build_system_update_command(manager, false).unwrap();
            let args: Vec<String> = cmd
                .get_args()
                .map(|arg| arg.to_string_lossy().to_string())
                .collect();
            assert!(
                args.iter().any(|arg| arg == "yt-dlp" || arg.contains("yt-dlp")),
                "{manager:?}: {args:?}"
            );
        }
        let apt = build_system_update_command(PackageManager::Apt, false).unwrap();
        let args: Vec<String> = apt
            .get_args()
            .map(|arg| arg.to_string_lossy().to_string())
            .collect();
        assert!(args[1].contains("--only-upgrade yt-dlp"), "{args:?}");
    }

    #[test]
    fn rejects_unknown_ytdlp_origin_for_update() {
        assert!(build_update_ytdlp_command(YtDlpOrigin::Unknown, false).is_err());
    }
}
