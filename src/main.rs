//! bin2csv: temperature measurements from logger BIN files to CSV.
//!
//! A candidate record is the marker `de c0 ba b0` followed by a 24-byte
//! little-endian payload. The layout is inferred, not documented by a vendor.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const MAGIC: [u8; 4] = [0xde, 0xc0, 0xba, 0xb0];
const PAYLOAD: usize = 24;
const MIN_TS: u32 = 1_262_304_000; // 2010-01-01T00:00:00+00:00
const MAX_TS: u32 = 4_102_444_800; // 2100-01-01T00:00:00+00:00
const HEADER: &str = "time_utc_iso;unix_ts;sensor_id_u32;u16_a;u16_b;raw_id_u32;temp_c;tail_u32";
const NO_RECORDS: &str = "Nie znaleziono rekordów pomiarowych (a==8, b==4).";
const USAGE: &str = "usage: bin2csv [-h] [--split] DATA.BIN OUTPUT";
const HELP: &str = "\
Export accepted temperature measurements from a logger BIN file to CSV.

positional arguments:
  DATA.BIN    wejściowy plik BIN
  OUTPUT      wyjściowy plik CSV; z --split prefiks plików CSV

options:
  -h, --help  show this help message and exit
  --split     osobny plik CSV dla każdego sensora: OUTPUT_sensor_XXXXXXXX.csv";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Record {
    sensor: u32,
    ts: u32,
    a: u16,
    b: u16,
    raw_id: u32,
    temp: f32,
    tail: u32,
}

/// Accepted records in file order. Truncated final records and candidates
/// that fail the filters are skipped; the search goes on after every marker.
fn parse(data: &[u8]) -> Vec<Record> {
    let mut records = Vec::new();
    let mut offset = 0;
    while let Some(found) = data[offset..].windows(MAGIC.len()).position(|window| window == MAGIC) {
        offset += found + MAGIC.len();
        let Some(p) = data.get(offset..offset + PAYLOAD) else { break };
        let u32_at = |i: usize| u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
        let u16_at = |i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
        let record = Record {
            sensor: u32_at(0),
            ts: u32_at(4),
            a: u16_at(8),
            b: u16_at(10),
            raw_id: u32_at(12),
            temp: f32::from_bits(u32_at(16)),
            tail: u32_at(20),
        };
        // The range check also rejects NaN and both infinities.
        if record.a == 8 && record.b == 4 && (MIN_TS..=MAX_TS).contains(&record.ts) && (-50.0..=150.0).contains(&record.temp) {
            records.push(record);
        }
    }
    records
}

/// `YYYY-MM-DDTHH:MM:SS+00:00`.
fn iso_utc(ts: u32) -> String {
    // Days to a civil date (Howard Hinnant's algorithm), for dates from 1970.
    let z = ts / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u32::from(month <= 2);
    let secs = ts % 86_400;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}+00:00", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Temperatures are written as float32: the shortest decimal text that reads
/// back as the same float32 (`21.3`, `21`, `-0.5`), never with an exponent.
fn csv(records: &[Record]) -> String {
    let mut out = format!("{HEADER}\r\n");
    for r in records {
        out += &format!("{};{};{};{};{};{};{};{}\r\n", iso_utc(r.ts), r.ts, r.sensor, r.a, r.b, r.raw_id, r.temp, r.tail);
    }
    out
}

fn shown(path: &OsStr) -> String {
    path.to_string_lossy().into_owned()
}

/// A file/path error or no accepted measurements.
enum Failure {
    Path(String),
    NoRecords,
}

fn io_error(path: &OsStr, error: std::io::Error) -> Failure {
    Failure::Path(format!("{}: {error}", shown(path)))
}

/// The output must not be the input: not the same path, nor a symbolic or hard link to it.
fn ensure_distinct(input: &OsStr, output: &OsStr) -> Result<(), Failure> {
    if same_file::is_same_file(input, output).unwrap_or(false) {
        return Err(Failure::Path(format!("Plik wyjściowy wskazuje na plik wejściowy: {}", shown(output))));
    }
    Ok(())
}

/// Accepted records sorted by time; equal times keep their file order.
fn read_records(input: &OsStr) -> Result<Vec<Record>, Failure> {
    let mut records = parse(&fs::read(input).map_err(|e| io_error(input, e))?);
    if records.is_empty() {
        return Err(Failure::NoRecords);
    }
    records.sort_by_key(|record| record.ts);
    Ok(records)
}

fn write(path: &OsStr, records: &[Record]) -> Result<(), Failure> {
    fs::write(Path::new(path), csv(records)).map_err(|e| io_error(path, e))
}

fn single(input: &OsStr, output: &OsStr) -> Result<(), Failure> {
    ensure_distinct(input, output)?;
    let records = read_records(input)?;
    write(output, &records)?;
    println!("OK: {} rekordów -> {}", records.len(), shown(output));
    Ok(())
}

fn split(input: &OsStr, prefix: &OsStr) -> Result<(), Failure> {
    let mut sensors: Vec<(u32, Vec<Record>)> = Vec::new();
    let mut index = HashMap::new();
    for record in read_records(input)? {
        let slot = *index.entry(record.sensor).or_insert_with(|| {
            sensors.push((record.sensor, Vec::new()));
            sensors.len() - 1
        });
        sensors[slot].1.push(record);
    }
    let outputs: Vec<OsString> = sensors.iter().map(|(sensor, _)| {
        let mut path = prefix.to_os_string();
        path.push(format!("_sensor_{sensor:08x}.csv"));
        path
    }).collect();
    // Every path is checked before any file is written.
    for output in &outputs {
        ensure_distinct(input, output)?;
    }
    for ((sensor, records), output) in sensors.iter().zip(&outputs) {
        write(output, records)?;
        println!("{sensor} ({sensor:08x}): {} rekordów -> {}", records.len(), shown(output));
    }
    Ok(())
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("{USAGE}\nbin2csv: error: {message}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut split_mode = false;
    let mut paths = Vec::new();
    let mut options = true;
    for arg in std::env::args_os().skip(1) {
        match arg.to_str() {
            Some("--") if options => options = false,
            Some("-h" | "--help") if options => {
                println!("{USAGE}\n\n{HELP}");
                return ExitCode::SUCCESS;
            }
            Some("--split") if options => split_mode = true,
            Some(text) if options && text.starts_with('-') && text.len() > 1 => {
                return usage_error(&format!("unrecognized arguments: {text}"));
            }
            _ => paths.push(arg),
        }
    }
    let result = match paths.as_slice() {
        [input, output] if split_mode => split(input, output),
        [input, output] => single(input, output),
        [] => return usage_error("the following arguments are required: DATA.BIN, OUTPUT"),
        [_] => return usage_error("the following arguments are required: OUTPUT"),
        [_, _, extra @ ..] => {
            let extra: Vec<String> = extra.iter().map(|arg| shown(arg)).collect();
            return usage_error(&format!("unrecognized arguments: {}", extra.join(" ")));
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::NoRecords) => {
            eprintln!("{NO_RECORDS}");
            ExitCode::from(2)
        }
        Err(Failure::Path(message)) => {
            eprintln!("Błąd: {message}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measurement(sensor: u32, ts: u32, a: u16, b: u16, temp: f32) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for field in [&sensor.to_le_bytes()[..], &ts.to_le_bytes(), &a.to_le_bytes(), &b.to_le_bytes(), &123u32.to_le_bytes(), &temp.to_le_bytes(), &456u32.to_le_bytes()] {
            bytes.extend_from_slice(field);
        }
        bytes
    }

    const TS: u32 = 1_735_689_600; // 2025-01-01T00:00:00+00:00

    fn valid() -> Vec<u8> {
        measurement(42, TS, 8, 4, 21.5)
    }

    #[test]
    fn a_valid_record_has_every_field() {
        assert_eq!(parse(&valid()), [Record { sensor: 42, ts: TS, a: 8, b: 4, raw_id: 123, temp: 21.5, tail: 456 }]);
        assert_eq!(csv(&parse(&valid())), format!("{HEADER}\r\n2025-01-01T00:00:00+00:00;{TS};42;8;4;123;21.5;456\r\n"));
    }

    #[test]
    fn filter_boundaries_are_inclusive() {
        for ts in [MIN_TS, MAX_TS] {
            for temp in [-50.0, 150.0] {
                let records = parse(&measurement(42, ts, 8, 4, temp));
                assert_eq!(records.iter().map(|r| (r.ts, r.temp)).collect::<Vec<_>>(), [(ts, temp)]);
            }
        }
    }

    #[test]
    fn invalid_measurements_are_filtered() {
        for (ts, a, b, temp) in [
            (0, 8, 4, 21.5), (946_684_800, 8, 4, 21.5), (MIN_TS - 1, 8, 4, 21.5), (MAX_TS + 1, 8, 4, 21.5),
            (TS, 7, 4, 21.5), (TS, 8, 3, 21.5), (TS, 8, 4, -50.01), (TS, 8, 4, 150.01),
            (TS, 8, 4, f32::NAN), (TS, 8, 4, f32::INFINITY), (TS, 8, 4, f32::NEG_INFINITY),
        ] {
            assert_eq!(parse(&measurement(42, ts, a, b, temp)), [], "{ts} {a} {b} {temp}");
        }
    }

    #[test]
    fn noise_rejected_candidates_and_every_truncation_length() {
        let valid = valid();
        for length in 0..valid.len() {
            let mut data = b"header".to_vec();
            data.extend(measurement(42, TS, 0, 4, 21.5));
            data.extend(b"noise");
            data.extend(&valid);
            data.extend(&valid[..length]);
            assert_eq!(parse(&data), parse(&valid), "{length}");
        }
    }

    #[test]
    fn empty_or_unrecognized_input() {
        for data in [&b""[..], b"random data", &MAGIC[..3]] {
            assert_eq!(parse(data), []);
        }
    }

    #[test]
    fn utc_times_match_the_previous_csv() {
        for (ts, text) in [
            (MIN_TS, "2010-01-01T00:00:00+00:00"), (MAX_TS, "2100-01-01T00:00:00+00:00"), (TS, "2025-01-01T00:00:00+00:00"),
            (1_709_164_800, "2024-02-29T00:00:00+00:00"), (1_709_251_199, "2024-02-29T23:59:59+00:00"), (MAX_TS - 1, "2099-12-31T23:59:59+00:00"),
        ] {
            assert_eq!(iso_utc(ts), text);
        }
    }

    #[test]
    fn temperatures_are_short_and_exact_float32() {
        for (value, text) in [
            (21.5f32, "21.5"), (21.3, "21.3"), (21.0, "21"), (0.0, "0"), (-0.0, "-0"), (-3.2, "-3.2"),
            (150.0, "150"), (-50.0, "-50"), (99.9, "99.9"), (-12.345, "-12.345"), (1e-5, "0.00001"), (149.99998, "149.99998"),
        ] {
            let line = csv(&[Record { sensor: 1, ts: TS, a: 8, b: 4, raw_id: 0, temp: value, tail: 0 }]);
            let field = line.lines().nth(1).unwrap().split(';').nth(6).unwrap();
            assert_eq!(field, text);
            // No precision is lost: the text reads back as the same float32.
            assert_eq!(field.parse::<f32>().unwrap().to_bits(), value.to_bits());
        }
    }
}
