//! The computer's clock: the local date and time, for scripts and plugins
//! that name files or stamp reports by date (the Lua sandbox has no `os`).

use crate::error::Result;
use crate::registry::{Command, CommandKind};
use crate::session::Session;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The computer's date and time now, in its time zone: `local` (`2026-11-28T16:45:00-08:00`),
/// `utc` (`2026-11-29T00:45:00Z`), `date` (`2026-11-28`), `time` (`16:45`), `second` (0 to 59),
/// `offset` (`-08:00`), `zone` (the time zone's name, such as `America/Los_Angeles`, or null when
/// the system's cannot be read: the local values are then UTC) and `unix` (seconds since
/// 1970-01-01 UTC). It reads the clock only.
#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClockNow {}

impl Command for ClockNow {
    const NAME: &'static str = "clock_now";
    const KIND: CommandKind = CommandKind::Query;
    fn run(self, _: &mut Session) -> Result<Value> {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let unix = i64::try_from(unix).unwrap_or(0);
        let zone = jiff::tz::TimeZone::try_system().ok();
        let offset = match (&zone, jiff::Timestamp::from_second(unix)) {
            (Some(tz), Ok(at)) => tz.to_offset(at).seconds(),
            _ => 0,
        };
        Ok(clock_json(unix, offset, zone.as_ref().and_then(|tz| tz.iana_name())))
    }
}

/// What `clock_now` returns for the time `unix` (seconds since 1970-01-01
/// UTC) in a zone `offset` seconds ahead of UTC (behind when negative),
/// named `zone`.
pub fn clock_json(unix: i64, offset: i32, zone: Option<&str>) -> Value {
    let (date, (h, m, s)) = civil(unix.saturating_add(i64::from(offset)));
    let (utc_date, (uh, um, us)) = civil(unix);
    let sign = if offset < 0 { '-' } else { '+' };
    let abs = offset.unsigned_abs();
    let offset_text = format!("{sign}{:02}:{:02}", abs / 3600, abs % 3600 / 60);
    json!({
        "local": format!("{date}T{h:02}:{m:02}:{s:02}{offset_text}"),
        "utc": format!("{utc_date}T{uh:02}:{um:02}:{us:02}Z"),
        "date": date,
        "time": format!("{h:02}:{m:02}"),
        "second": s,
        "offset": offset_text,
        "zone": zone,
        "unix": unix,
    })
}

/// `YYYY-MM-DD` and (hours, minutes, seconds) of `secs` seconds since 1970-01-01.
fn civil(secs: i64) -> (String, (i64, i64, i64)) {
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, mo, d) = crate::i18n::civil_from_days(days);
    (format!("{y:04}-{mo:02}-{d:02}"), (rest / 3600, rest % 3600 / 60, rest % 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_written_in_the_local_zone_and_in_utc() {
        // 2026-11-29 00:45:07 UTC is 16:45 the day before eight hours behind.
        let unix = 1_795_913_107;
        let v = clock_json(unix, -8 * 3600, Some("America/Los_Angeles"));
        assert_eq!(v["local"], "2026-11-28T16:45:07-08:00");
        assert_eq!(v["utc"], "2026-11-29T00:45:07Z");
        assert_eq!(v["date"], "2026-11-28");
        assert_eq!(v["time"], "16:45");
        assert_eq!(v["second"], 7);
        assert_eq!(v["offset"], "-08:00");
        assert_eq!(v["zone"], "America/Los_Angeles");
        assert_eq!(v["unix"], unix);
        // Ahead by a fraction of an hour, and an unknown zone.
        let v = clock_json(unix, 5 * 3600 + 45 * 60, None);
        assert_eq!(v["local"], "2026-11-29T06:30:07+05:45");
        assert_eq!(v["zone"], Value::Null);
        assert_eq!(clock_json(0, 0, None)["local"], "1970-01-01T00:00:00+00:00");
    }
}
