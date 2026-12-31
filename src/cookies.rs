use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

fn cookies_cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("deoiindlp")
}

fn has_netscape_cookie_line(text: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim();
        !trimmed.is_empty() && !trimmed.starts_with('#') && line.split('\t').count() >= 7
    })
}

fn sanitize_field(value: &str) -> String {
    value.replace(['\t', '\r', '\n'], "")
}

pub fn convert_json_to_netscape(text: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|err| format!("El archivo parece JSON pero no es válido: {err}"))?;
    let cookies = match &value {
        Value::Array(items) => items.as_slice(),
        Value::Object(map) => map
            .get("cookies")
            .and_then(|cookies| cookies.as_array())
            .map(|items| items.as_slice())
            .ok_or_else(|| "El JSON no contiene una lista de cookies.".to_string())?,
        _ => return Err("El JSON no contiene una lista de cookies.".to_string()),
    };

    let mut lines = vec![
        "# Netscape HTTP Cookie File".to_string(),
        "# Convertido automáticamente por deoiinDLP.".to_string(),
        String::new(),
    ];
    let mut count = 0usize;
    for item in cookies {
        let Some(cookie) = item.as_object() else {
            continue;
        };
        let name = cookie
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let value = cookie
            .get("value")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        let domain = cookie
            .get("domain")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if name.is_empty() || domain.is_empty() {
            continue;
        }
        let host_only = cookie.get("hostOnly").and_then(|value| value.as_bool());
        let include_subdomains = match host_only {
            Some(true) => false,
            Some(false) => true,
            None => domain.starts_with('.'),
        };
        let path = cookie
            .get("path")
            .and_then(|value| value.as_str())
            .filter(|path| !path.is_empty())
            .unwrap_or("/");
        let secure = cookie
            .get("secure")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        let expiration = cookie
            .get("expirationDate")
            .or_else(|| cookie.get("expires"))
            .or_else(|| cookie.get("expiration"))
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0);
        let expiration = if expiration.is_finite() && expiration > 0.0 {
            expiration as i64
        } else {
            0
        };
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            sanitize_field(domain),
            if include_subdomains { "TRUE" } else { "FALSE" },
            sanitize_field(path),
            if secure { "TRUE" } else { "FALSE" },
            expiration,
            sanitize_field(name),
            sanitize_field(value)
        ));
        count += 1;
    }

    if count == 0 {
        return Err("El archivo JSON no contiene cookies válidas (name, value y domain).".to_string());
    }
    Ok(lines.join("\n") + "\n")
}

pub fn prepare_cookies_file(path: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|err| format!("No se pudo leer {}: {err}", path.display()))?;
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();

    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        let converted = convert_json_to_netscape(trimmed)?;
        let dir = cookies_cache_dir();
        std::fs::create_dir_all(&dir)
            .map_err(|err| format!("No se pudo crear {}: {err}", dir.display()))?;
        let mut hasher = DefaultHasher::new();
        path.to_string_lossy().hash(&mut hasher);
        let output = dir.join(format!("cookies-{:x}.txt", hasher.finish()));
        std::fs::write(&output, converted)
            .map_err(|err| format!("No se pudo guardar {}: {err}", output.display()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&output, std::fs::Permissions::from_mode(0o600));
        }
        Ok(output)
    } else if has_netscape_cookie_line(&text) {
        Ok(path.to_path_buf())
    } else {
        Err(
            "El archivo no está en formato Netscape ni es un JSON de cookies válido. Exporta las cookies como cookies.txt (Netscape) o como JSON desde el navegador."
                .to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_cookie_editor_json_to_netscape() {
        let json = r#"[
            {"domain": ".youtube.com", "expirationDate": 1808066408.8, "hostOnly": false,
             "name": "SID", "path": "/", "secure": true, "value": "abc"},
            {"domain": "accounts.google.com", "hostOnly": true, "name": "NID",
             "path": "/", "secure": true, "value": "xyz"}
        ]"#;
        let converted = convert_json_to_netscape(json).unwrap();
        let lines: Vec<&str> = converted
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .collect();
        assert_eq!(lines.len(), 2);
        let fields: Vec<&str> = lines[0].split('\t').collect();
        assert_eq!(fields, vec![".youtube.com", "TRUE", "/", "TRUE", "1808066408", "SID", "abc"]);
        let fields: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(fields, vec!["accounts.google.com", "FALSE", "/", "TRUE", "0", "NID", "xyz"]);
    }

    #[test]
    fn rejects_json_without_cookies() {
        assert!(convert_json_to_netscape("[]").is_err());
        assert!(convert_json_to_netscape("{\"foo\": 1}").is_err());
        assert!(convert_json_to_netscape("not json").is_err());
    }

    #[test]
    fn keeps_netscape_file_unchanged() {
        let path = std::env::temp_dir().join(format!(
            "deoiindlp-cookies-test-{}-netscape.txt",
            std::process::id()
        ));
        std::fs::write(
            &path,
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tabc\n",
        )
        .unwrap();
        let prepared = prepare_cookies_file(&path).unwrap();
        assert_eq!(prepared, path);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_unknown_text_file() {
        let path = std::env::temp_dir().join(format!(
            "deoiindlp-cookies-test-{}-text.txt",
            std::process::id()
        ));
        std::fs::write(&path, "esto no es un archivo de cookies").unwrap();
        assert!(prepare_cookies_file(&path).is_err());
        let _ = std::fs::remove_file(path);
    }
}
