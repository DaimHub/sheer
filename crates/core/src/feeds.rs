//! Parsers for the few things that come from the network, and for Steam's own files.
use crate::date::Date;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub region: String,
    pub lat: f64,
    pub lon: f64,
}

/// Open-Meteo's geocoding answer: every town of that name, so the user can pick.
pub fn towns(json: &str) -> Vec<Town> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let region = [s(t, "admin1"), s(t, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
            Some(Town { name: s(t, "name"), region, lat: t["latitude"].as_f64()?, lon: t["longitude"].as_f64()? })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub fn sky(code: i64) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        _ => Sky::Cloudy,
    }
}

/// The weather at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// In seconds, on the clocks of the town.
    pub at: i64,
    pub temp: f32,
    pub feels: f32,
    pub wind: f32,
    pub humidity: f32,
    pub sky: Sky,
    pub day: bool,
    /// The chance of rain.
    pub rain: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub now: Moment,
    /// This hour and those after it.
    pub hours: Vec<Moment>,
    /// Date, low, high, sky.
    pub days: Vec<(Date, f32, f32, Sky)>,
    /// How far the clocks of the town are ahead of UTC, in seconds.
    pub ahead: i64,
}
const HOUR: i64 = 3600;

impl Weather {
    /// Time goes on, also without a network. What was expected for this hour then takes the place of what was measured
    /// an hour ago. True if anything has changed. Without `hours` nothing is known any more.
    pub fn turn(&mut self, utc: i64) -> bool {
        let now = utc + self.ahead;
        let (hours, days) = (self.hours.len(), self.days.len());
        self.hours.retain(|h| h.at + HOUR > now);
        self.days.retain(|d| d.0 >= Date::of(now));
        let old = now - self.now.at >= HOUR;
        if let Some(h) = self.hours.first().filter(|h| old && h.at <= now) {
            self.now = *h;
        }
        old || (hours, days) != (self.hours.len(), self.days.len())
    }
}

pub fn weather(json: &str) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let f = |x: &Value| x.as_f64().unwrap_or(0.0) as f32;
    // As in `2026-12-24T11:15`.
    let time = |x: &Value| {
        let (day, clock) = x.as_str()?.split_once('T')?;
        let (h, m) = clock.split_once(':')?;
        Some(Date::parse(day)?.at(h.parse::<u8>().ok()? as i64 * 60 + m.parse::<u8>().ok()? as i64))
    };
    let moment = |x: &dyn Fn(&str) -> Value| {
        Some(Moment {
            at: time(&x("time"))?,
            temp: f(&x("temperature_2m")),
            feels: f(&x("apparent_temperature")),
            wind: f(&x("wind_speed_10m")),
            humidity: f(&x("relative_humidity_2m")),
            sky: sky(x("weather_code").as_i64()?),
            day: x("is_day").as_i64() != Some(0),
            rain: f(&x("precipitation_probability")),
        })
    };
    let c = v.get("current")?;
    let now = moment(&|k| c[k].clone())?;
    let h = &v["hourly"];
    let hours = (0..h["time"].as_array()?.len()).filter_map(|i| moment(&|k| h[k][i].clone())).filter(|h| h.at + HOUR > now.at).collect();
    let d = &v["daily"];
    let days = d["time"]
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, t)| Some((Date::parse(t.as_str()?)?, f(&d["temperature_2m_min"][i]), f(&d["temperature_2m_max"][i]), sky(d["weather_code"][i].as_i64()?))))
        .collect();
    Some(Weather { now, hours, days, ahead: v["utc_offset_seconds"].as_i64().unwrap_or(0) })
}

/// The public contributions calendar of a GitHub profile: `(date, level 0-4, count)`, oldest first.
pub fn contributions(html: &str) -> Vec<(Date, u8, u32)> {
    let attr = |tag: &str, k: &str| -> Option<String> {
        let s = tag.find(&format!("{k}=\""))? + k.len() + 2;
        Some(tag[s..].split('"').next()?.to_string())
    };
    let mut counts = std::collections::HashMap::new();
    for t in html.split("<tool-tip").skip(1) {
        let (Some(id), Some(text)) = (attr(t.split('>').next().unwrap_or(""), "for"), t.split('>').nth(1)) else { continue };
        let n = text.trim_start().split(' ').next().unwrap_or("").replace(',', "").parse::<u32>().unwrap_or(0);
        counts.insert(id, n);
    }
    let mut out: Vec<_> = html
        .split("<td")
        .skip(1)
        .filter_map(|t| {
            let tag = t.split('>').next()?;
            let date = Date::parse(&attr(tag, "data-date")?)?;
            let n = attr(tag, "id").and_then(|id| counts.get(&id).copied()).unwrap_or(0);
            Some((date, attr(tag, "data-level")?.parse().ok()?, n))
        })
        .collect();
    out.sort();
    out
}

/// `"key" "value"` pairs anywhere in a Valve KeyValues file.
pub fn vdf<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .filter_map(|l| {
            let mut q = l.split('"');
            q.next()?;
            let k = q.next()?;
            q.next()?;
            let v = q.next()?;
            k.eq_ignore_ascii_case(key).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_a_london() {
        let t = towns(
            r#"{"results":[{"name":"London","admin1":"England","country":"United Kingdom","latitude":51.5,"longitude":-0.1},{"name":"London","admin1":"Ontario","country":"Canada","latitude":42.9,"longitude":-81.2}]}"#,
        );
        assert_eq!(t[1].region, "Ontario, Canada");
        assert!(towns("{}").is_empty() && towns("x").is_empty());
    }
    #[test]
    fn reads_weather() {
        let w = weather(
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":5.1,"apparent_temperature":2.0,"wind_speed_10m":9,"relative_humidity_2m":80,"weather_code":61,"is_day":1},
          "hourly":{"time":["2026-12-24T10:00","2026-12-24T11:00","2026-12-24T12:00"],"temperature_2m":[4,5,6],"weather_code":[3,61,0],"precipitation_probability":[1,2,3]},
          "daily":{"time":["2026-12-24"],"temperature_2m_min":[1],"temperature_2m_max":[7],"weather_code":[95]}}"#,
        )
        .unwrap();
        assert_eq!((w.now.sky, w.hours.len(), w.hours[0].at, w.days[0].3), (Sky::Rain, 2, Date::new(2026, 12, 24).at(11 * 60), Sky::Storm));
        assert!(weather("{}").is_none());
    }
    #[test]
    fn the_weather_goes_on_without_a_network() {
        let day = Date::new(2026, 12, 24);
        let sample = |at: i64| Moment { at, temp: (at / HOUR % 50) as f32, feels: 0.0, wind: 0.0, humidity: 0.0, sky: Sky::Clear, day: true, rain: 0.0 };
        let mut seed = 7u64;
        let mut some = |n: i64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as i64 % n
        };
        for _ in 0..500 {
            // Asked at some minute of the day, somewhere on earth.
            let (ahead, asked) = ((some(105) - 48) * 900, some(24 * 60));
            let first = day.at(asked - asked % 60);
            let mut w = Weather {
                now: Moment { temp: 99.0, ..sample(day.at(asked)) },
                hours: (0..7 * 24 - asked / 60).map(|h| sample(first + h * HOUR)).collect(),
                days: (0..7).map(|d| (day.add(d), 0.0, 1.0, Sky::Clear)).collect(),
                ahead,
            };
            let mut here = day.at(asked);
            assert!(!w.turn(here - ahead), "nothing has changed yet");
            for _ in 0..40 {
                let last = w.now.at;
                here += some(9 * 60) * 60 + some(60);
                w.turn(here - ahead);
                assert!(!w.turn(here - ahead) || w.hours.is_empty(), "the same moment again");
                let Some(h) = w.hours.first() else {
                    assert!(here >= day.add(7).at(0));
                    break;
                };
                assert!(h.at <= here && here < h.at + HOUR);
                assert_eq!(w.days[0].0, Date::of(here), "today comes first");
                assert!(here - w.now.at < HOUR && w.now.at >= last);
                assert!(w.now.temp == 99.0 && w.now.at == day.at(asked) || w.now == sample(w.now.at));
            }
        }
    }
    #[test]
    fn reads_contributions() {
        let h = r#"<td data-date="2026-12-24" id="d-0-1" data-level="3" role="x"></td><td data-date="2026-12-23" id="d-0-0" data-level="0"></td>
          <tool-tip id="t1" for="d-0-1" x>13 contributions on December 24th.</tool-tip><tool-tip for="d-0-0">No contributions on December 23rd.</tool-tip>"#;
        assert_eq!(contributions(h), [(Date::new(2026, 12, 23), 0, 0), (Date::new(2026, 12, 24), 3, 13)]);
    }
    #[test]
    fn reads_steam() {
        assert_eq!(vdf("\"AppState\"\n{\n\t\"appid\"\t\t\"322170\"\n\t\"name\"\t\t\"Geometry Dash\"\n}", "name"), ["Geometry Dash"]);
    }
}
