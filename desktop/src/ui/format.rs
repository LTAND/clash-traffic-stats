use std::net::IpAddr;

#[inline]
pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_string();
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let mut v = bytes as f64 / 1024.0;
    let mut i = 0usize;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    let unit = UNITS[i];
    if v >= 100.0 {
        format!("{v:.0} {unit}")
    } else if v >= 10.0 {
        format!("{v:.1} {unit}")
    } else {
        format!("{v:.2} {unit}")
    }
}

pub fn clash_app_direct_rule(app: &str) -> Option<String> {
    let trimmed = app.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("System / Unknown")
        || trimmed.contains([',', '\r', '\n'])
    {
        return None;
    }
    Some(format!("PROCESS-NAME,{trimmed},DIRECT"))
}

pub fn clash_host_rule(host: &str, action: &str) -> Option<String> {
    let trimmed = host.trim();
    if trimmed.is_empty() || trimmed == "(unknown)" || trimmed.contains([',', '\r', '\n']) {
        return None;
    }
    let act_trimmed = action.trim();
    let act = if act_trimmed.eq_ignore_ascii_case("DIRECT") {
        "DIRECT"
    } else if act_trimmed.eq_ignore_ascii_case("REJECT") {
        "REJECT"
    } else {
        return None;
    };

    let looks_like_ip = trimmed
        .bytes()
        .all(|b| b.is_ascii_hexdigit() || b == b'.' || b == b':');
    if looks_like_ip && let Ok(ip) = trimmed.parse::<IpAddr>() {
        return Some(match ip {
            IpAddr::V4(_) => format!("IP-CIDR,{ip}/32,{act},no-resolve"),
            IpAddr::V6(_) => format!("IP-CIDR6,{ip}/128,{act},no-resolve"),
        });
    }
    Some(format!("DOMAIN,{trimmed},{act}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_with_expected_precision() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_bytes(250 * 1024 * 1024), "250 MB");
    }

    #[test]
    fn generates_valid_rules_and_rejects_unknowns() {
        assert_eq!(
            clash_app_direct_rule("Weixin.exe"),
            Some("PROCESS-NAME,Weixin.exe,DIRECT".to_string())
        );
        assert_eq!(clash_app_direct_rule("System / Unknown"), None);
        assert_eq!(clash_app_direct_rule("  "), None);
        assert_eq!(clash_app_direct_rule("bad,name.exe"), None);
        assert_eq!(clash_app_direct_rule("bad\nname.exe"), None);

        assert_eq!(
            clash_host_rule("example.com", "DIRECT"),
            Some("DOMAIN,example.com,DIRECT".to_string())
        );
        assert_eq!(
            clash_host_rule("ad.example.com", "reject"),
            Some("DOMAIN,ad.example.com,REJECT".to_string())
        );
        assert_eq!(
            clash_host_rule("1.2.3.4", "DIRECT"),
            Some("IP-CIDR,1.2.3.4/32,DIRECT,no-resolve".to_string())
        );
        assert_eq!(
            clash_host_rule("2001:db8::1", "REJECT"),
            Some("IP-CIDR6,2001:db8::1/128,REJECT,no-resolve".to_string())
        );
        assert_eq!(clash_host_rule("(unknown)", "DIRECT"), None);
        assert_eq!(clash_host_rule("example.com", "PROXY"), None);
    }
}
