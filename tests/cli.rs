//! The bin2csv command against files in a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const TS: u32 = 1_735_689_600; // 2025-01-01T00:00:00+00:00
const HEADER: &str = "time_utc_iso;unix_ts;sensor_id_u32;u16_a;u16_b;raw_id_u32;temp_c;tail_u32";

fn measurement(sensor: u32, ts: u32, a: u16) -> Vec<u8> {
    let mut bytes = vec![0xde, 0xc0, 0xba, 0xb0];
    for field in [&sensor.to_le_bytes()[..], &ts.to_le_bytes(), &a.to_le_bytes(), &4u16.to_le_bytes(), &123u32.to_le_bytes(), &21.5f32.to_le_bytes(), &456u32.to_le_bytes()] {
        bytes.extend_from_slice(field);
    }
    bytes
}

fn row(sensor: u32, ts: u32, time: &str) -> String {
    format!("{time};{ts};{sensor};8;4;123;21.5;456")
}

/// A fresh directory with `input data.BIN`, removed afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let dir = Dir(path);
        fs::write(dir.input(), measurement(42, TS, 8)).unwrap();
        dir
    }

    fn input(&self) -> PathBuf {
        self.0.join("input data.BIN")
    }

    fn run(&self, args: &[&Path]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_bin2csv")).args(args).current_dir(&self.0).output().unwrap()
    }

    fn csv(&self, name: &str) -> Vec<String> {
        let text = fs::read_to_string(self.0.join(name)).unwrap();
        assert!(text.ends_with("\r\n"), "{text:?}");
        text.split_terminator("\r\n").map(str::to_owned).collect()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn single_export_sorts_keeps_duplicates_and_overwrites_csv() {
    let dir = Dir::new();
    fs::write(dir.input(), [measurement(2, TS + 10, 8), measurement(42, TS, 8), measurement(42, TS, 8)].concat()).unwrap();
    let output = dir.0.join("output data.csv");
    fs::write(&output, "old CSV").unwrap();
    let result = dir.run(&[&dir.input(), &output]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr(&result));
    let first = row(42, TS, "2025-01-01T00:00:00+00:00");
    assert_eq!(dir.csv("output data.csv"), [HEADER.to_string(), first.clone(), first, row(2, TS + 10, "2025-01-01T00:00:10+00:00")]);
    assert_eq!(String::from_utf8_lossy(&result.stdout).trim_end(), format!("OK: 3 rekordów -> {}", output.display()));
}

#[test]
fn split_exports_match_the_single_export() {
    let dir = Dir::new();
    let data = [measurement(2, TS + 20, 8), measurement(42, TS + 10, 8), measurement(2, TS, 8), measurement(42, TS + 10, 8)].concat();
    fs::write(dir.input(), data).unwrap();
    assert!(dir.run(&[&dir.input(), Path::new("combined.csv")]).status.success());
    let result = dir.run(&[Path::new("--split"), &dir.input(), &dir.0.join("out")]);
    assert_eq!(result.status.code(), Some(0), "{}", stderr(&result));
    let all = dir.csv("combined.csv");
    for sensor in [2u32, 42] {
        let mut expected = vec![HEADER.to_string()];
        expected.extend(all[1..].iter().filter(|row| row.split(';').nth(2) == Some(&sensor.to_string())).cloned());
        assert_eq!(dir.csv(&format!("out_sensor_{sensor:08x}.csv")), expected);
    }
    let names: Vec<String> = fs::read_dir(&dir.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("out_sensor_")).collect();
    assert_eq!(names.len(), 2);
    // Sensors in order of their first measurement in time.
    let out = dir.0.join("out");
    assert_eq!(String::from_utf8_lossy(&result.stdout).lines().collect::<Vec<_>>(), [
        format!("2 (00000002): 2 rekordów -> {}_sensor_00000002.csv", out.display()),
        format!("42 (0000002a): 2 rekordów -> {}_sensor_0000002a.csv", out.display()),
    ]);
}

#[test]
fn no_measurements_keep_existing_output() {
    let dir = Dir::new();
    let valid = measurement(42, TS, 8);
    for data in [&b""[..], b"junk", &measurement(42, TS, 0), &valid[..valid.len() - 1]] {
        fs::write(dir.input(), data).unwrap();
        for split in [false, true] {
            let output = dir.0.join(if split { "out_sensor_0000002a.csv" } else { "out" });
            fs::write(&output, "existing CSV").unwrap();
            let prefix = dir.0.join("out");
            let result = if split { dir.run(&[Path::new("--split"), &dir.input(), &prefix]) } else { dir.run(&[&dir.input(), &prefix]) };
            assert_eq!(result.status.code(), Some(2));
            assert_eq!(stderr(&result).trim_end(), "Nie znaleziono rekordów pomiarowych (a==8, b==4).");
            assert_eq!(fs::read_to_string(&output).unwrap(), "existing CSV");
        }
    }
}

#[test]
fn file_errors_exit_1_without_outputs() {
    let dir = Dir::new();
    for split in [&[][..], &[Path::new("--split")]] {
        let result = dir.run(&[split, &[&dir.0.join("missing.BIN"), &dir.0.join("out")]].concat());
        assert_eq!(result.status.code(), Some(1));
        assert!(stderr(&result).starts_with("Błąd: "), "{}", stderr(&result));
        let result = dir.run(&[split, &[&dir.input(), &dir.0.join("missing").join("out")]].concat());
        assert_eq!(result.status.code(), Some(1));
        assert!(stderr(&result).starts_with("Błąd: "), "{}", stderr(&result));
    }
    assert!(fs::read_dir(&dir.0).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().starts_with("out")));
}

#[test]
fn the_input_is_never_overwritten() {
    let dir = Dir::new();
    let original = fs::read(dir.input()).unwrap();
    let hard = dir.0.join("hard.csv");
    fs::hard_link(dir.input(), &hard).unwrap();
    fs::hard_link(dir.input(), dir.0.join("hard_sensor_0000002a.csv")).unwrap();
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut outputs = vec![dir.input(), hard];
    #[cfg(unix)]
    {
        let symbolic = dir.0.join("symbolic.csv");
        std::os::unix::fs::symlink(dir.input(), &symbolic).unwrap();
        std::os::unix::fs::symlink(dir.input(), dir.0.join("symbolic_sensor_0000002a.csv")).unwrap();
        outputs.push(symbolic);
    }
    for output in &outputs {
        let result = dir.run(&[&dir.input(), output]);
        assert_eq!(result.status.code(), Some(1), "{}", output.display());
        assert!(stderr(&result).contains("Plik wyjściowy wskazuje na plik wejściowy"));
    }
    let prefixes: &[&str] = if cfg!(unix) { &["hard", "symbolic"] } else { &["hard"] };
    for prefix in prefixes {
        let result = dir.run(&[Path::new("--split"), &dir.input(), &dir.0.join(prefix)]);
        assert_eq!(result.status.code(), Some(1), "{prefix}");
    }
    assert_eq!(fs::read(dir.input()).unwrap(), original);
}

#[test]
fn split_checks_every_path_before_writing() {
    let dir = Dir::new();
    let source = dir.0.join("out_sensor_00000002.csv");
    let original = [measurement(1, TS, 8), measurement(2, TS + 10, 8)].concat();
    fs::write(&source, &original).unwrap();
    let result = dir.run(&[Path::new("--split"), &source, &dir.0.join("out")]);
    assert_eq!(result.status.code(), Some(1));
    assert_eq!(fs::read(&source).unwrap(), original);
    assert!(!dir.0.join("out_sensor_00000001.csv").exists());
}

#[test]
fn help_and_usage() {
    let dir = Dir::new();
    let help = dir.run(&[Path::new("--help")]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).starts_with("usage: bin2csv"));
    for args in [&[][..], &[Path::new("only.BIN")], &[Path::new("a"), Path::new("b"), Path::new("c")], &[Path::new("--bogus"), Path::new("a"), Path::new("b")]] {
        let result = dir.run(args);
        assert_eq!(result.status.code(), Some(2), "{args:?}");
        assert!(stderr(&result).starts_with("usage: bin2csv"), "{args:?}");
    }
}
