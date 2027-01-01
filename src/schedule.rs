use std::time::{SystemTime, UNIX_EPOCH};

pub fn local_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn local_tm(timestamp: i64) -> Option<libc::tm> {
    let time = timestamp as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let result = unsafe { libc::localtime_r(&time, &mut tm) };
    if result.is_null() {
        None
    } else {
        Some(tm)
    }
}

pub fn format_local_datetime(timestamp: i64) -> String {
    match local_tm(timestamp) {
        Some(tm) => format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min
        ),
        None => "fecha desconocida".to_string(),
    }
}

pub fn split_local_datetime(timestamp: i64) -> (String, String) {
    match local_tm(timestamp) {
        Some(tm) => (
            format!(
                "{:04}-{:02}-{:02}",
                tm.tm_year + 1900,
                tm.tm_mon + 1,
                tm.tm_mday
            ),
            format!("{:02}:{:02}", tm.tm_hour, tm.tm_min),
        ),
        None => (String::new(), String::new()),
    }
}

pub fn parse_local_datetime(date: &str, time: &str) -> Result<i64, String> {
    let date = date.trim();
    let time = time.trim();
    if date.is_empty() || time.is_empty() {
        return Err("Escribe la fecha (AAAA-MM-DD) y la hora (HH:MM) para programar la descarga.".to_string());
    }
    let date_parts: Vec<&str> = date.split('-').collect();
    if date_parts.len() != 3
        || date_parts.iter().any(|part| {
            part.is_empty() || !part.chars().all(|c| c.is_ascii_digit())
        })
    {
        return Err("La fecha debe tener el formato AAAA-MM-DD.".to_string());
    }
    let year: i32 = date_parts[0]
        .parse()
        .map_err(|_| "El año de la fecha no es válido.".to_string())?;
    let month: i32 = date_parts[1]
        .parse()
        .map_err(|_| "El mes de la fecha no es válido.".to_string())?;
    let day: i32 = date_parts[2]
        .parse()
        .map_err(|_| "El día de la fecha no es válido.".to_string())?;
    let time_parts: Vec<&str> = time.split(':').collect();
    if !(2..=3).contains(&time_parts.len())
        || time_parts.iter().any(|part| {
            part.is_empty() || !part.chars().all(|c| c.is_ascii_digit())
        })
    {
        return Err("La hora debe tener el formato HH:MM.".to_string());
    }
    let hour: i32 = time_parts[0]
        .parse()
        .map_err(|_| "La hora no es válida.".to_string())?;
    let minute: i32 = time_parts[1]
        .parse()
        .map_err(|_| "Los minutos no son válidos.".to_string())?;
    let second: i32 = if time_parts.len() == 3 {
        time_parts[2]
            .parse()
            .map_err(|_| "Los segundos no son válidos.".to_string())?
    } else {
        0
    };
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        return Err("La fecha o la hora están fuera de rango.".to_string());
    }
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = year - 1900;
    tm.tm_mon = month - 1;
    tm.tm_mday = day;
    tm.tm_hour = hour;
    tm.tm_min = minute;
    tm.tm_sec = second;
    tm.tm_isdst = -1;
    let timestamp = unsafe { libc::mktime(&mut tm) };
    if timestamp == -1 {
        return Err("La fecha indicada no es válida.".to_string());
    }
    let timestamp = timestamp as i64;
    let roundtrip = local_tm(timestamp)
        .ok_or_else(|| "No se pudo interpretar la fecha indicada.".to_string())?;
    if roundtrip.tm_year != year - 1900
        || roundtrip.tm_mon != month - 1
        || roundtrip.tm_mday != day
        || roundtrip.tm_hour != hour
        || roundtrip.tm_min != minute
        || roundtrip.tm_sec != second
    {
        return Err("La fecha indicada no existe en el calendario.".to_string());
    }
    Ok(timestamp)
}

pub fn is_due(scheduled_at: Option<i64>, now: i64) -> bool {
    match scheduled_at {
        Some(timestamp) => timestamp <= now,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_local_datetime_roundtrip() {
        let parsed = parse_local_datetime("2030-05-17", "14:35").unwrap();
        let (date, time) = split_local_datetime(parsed);
        assert_eq!(date, "2030-05-17");
        assert_eq!(time, "14:35");
        assert_eq!(format_local_datetime(parsed), "2030-05-17 14:35");
    }

    #[test]
    fn rejects_invalid_schedule_values() {
        assert!(parse_local_datetime("2030-02-30", "10:00").is_err());
        assert!(parse_local_datetime("17-05-2030", "10:00").is_err());
        assert!(parse_local_datetime("2030-05-17", "25:00").is_err());
        assert!(parse_local_datetime("", "10:00").is_err());
        assert!(parse_local_datetime("2030-05-17", "10:00:99").is_err());
    }

    #[test]
    fn checks_schedule_due_state() {
        assert!(is_due(None, 100));
        assert!(is_due(Some(100), 100));
        assert!(is_due(Some(99), 100));
        assert!(!is_due(Some(101), 100));
    }
}
