# BIN temperature logger parser

![Made with AI](https://raw.githubusercontent.com/ajsem1337/ajsem1337/main/assets/made-with-ai.svg)
[![CI](https://img.shields.io/github/actions/workflow/status/ajsem1337/psi-bin-temperature-parser/tests.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=F2C9DC&label=CI&labelColor=161B22)](https://github.com/ajsem1337/psi-bin-temperature-parser/actions/workflows/tests.yml)

`bin2csv` extracts temperature logs from proprietary `.BIN` files produced by
data loggers using `de c0 ba b0` record markers. One program for Linux and
Windows, no runtime dependencies.

Version 1.0 replaces the Python scripts, which stay unmaintained on the
[`legacy-python`](https://github.com/ajsem1337/psi-bin-temperature-parser/tree/legacy-python)
branch. Changes: [CHANGELOG.md](CHANGELOG.md).

## Install

Download the archive for your system from
[GitHub Releases](https://github.com/ajsem1337/psi-bin-temperature-parser/releases)
together with `SHA256SUMS`, check it and unpack it:

```sh
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf psi-bin-temperature-parser-*-x86_64-linux.tar.gz
```

```powershell
Get-FileHash .\psi-bin-temperature-parser-*-x86_64-windows.zip   # compare with SHA256SUMS
Expand-Archive .\psi-bin-temperature-parser-*-x86_64-windows.zip
```

The Linux binary is statically linked and runs on any x86_64 distribution.

## Features

- Extracts UTC timestamps, sensor IDs and temperatures from binary logs.
- Filters candidates by type, timestamp and temperature range.
- Sorts measurements chronologically, retaining duplicate measurements.
- Exports UTF-8 CSV with a semicolon separator and a header row.
- Supports a single CSV or one CSV per sensor ID.
- Rejects output paths that would overwrite the input, including symbolic and
  hard links to the input file.

## Usage

```sh
bin2csv DATA.BIN out.csv
bin2csv --split DATA.BIN outprefix
```

The second command produces names such as `outprefix_sensor_0000002a.csv`.
The suffix is the sensor ID as eight lowercase hexadecimal digits; the ID in
the CSV is decimal. `bin2csv --help` shows the arguments. Quote paths
containing spaces. Output directories must already exist. Existing output CSVs
are overwritten.

Both commands use these columns:

```text
time_utc_iso;unix_ts;sensor_id_u32;u16_a;u16_b;raw_id_u32;temp_c;tail_u32
```

Lines end with CRLF. Timestamps use UTC with an explicit `+00:00` offset.
Temperatures are the logger's 32-bit values, written with the fewest digits
that read back as exactly the same value (`21.3`, `21`, `-0.5`), never with an
exponent; the decimal separator is a point. When importing into a spreadsheet, select `;` as
the separator and a locale that recognizes decimal points.

Exit codes: `0` for success, `1` for file/path errors, and `2` for no accepted
measurements or invalid command arguments. If no measurements pass the filters,
no output is written. File/path errors are reported to stderr.
Split export can leave earlier CSVs in place if a later file cannot be written.

## Inferred record format and limitations

The layout is inferred from a hex dump, not a vendor specification. Each
candidate consists of the four-byte marker `de c0 ba b0` and a 24-byte payload.
All numeric fields are little-endian:

| Payload offset | Type | CSV field | Interpretation |
| --- | --- | --- | --- |
| 0 | uint32 | `sensor_id_u32` | Sensor ID |
| 4 | uint32 | `unix_ts` | Unix timestamp in seconds |
| 8 | uint16 | `u16_a` | Assumed type field; must equal 8 |
| 10 | uint16 | `u16_b` | Assumed format field; must equal 4 |
| 12 | uint32 | `raw_id_u32` | Unknown ID |
| 16 | float32 | `temp_c` | Assumed temperature in degrees Celsius |
| 20 | uint32 | `tail_u32` | Unknown trailing field; no checksum validation |

Accepted timestamps run from `2010-01-01T00:00:00+00:00` through
`2100-01-01T00:00:00+00:00`, inclusive. Accepted temperatures run from −50 to
150 °C, inclusive; NaN and infinity are rejected. These are fixed heuristic
filters, so legitimate readings outside these ranges will also be excluded.
Truncated final records and candidates that fail the filters are skipped.

The parser scans for markers, so coincidental byte sequences can produce false
positives. The unknown fields are exported without interpretation. Files and
accepted records are held in memory; very large logs may require substantial
RAM. No real BIN samples are included in this repository; tests use synthetic
records and cannot establish compatibility with every logger.

`bin2csv` runs locally and does not send log data anywhere. Check the inferred
binary format against known measurements before relying on exported readings.

## Development

```sh
cargo test
cargo build --release   # target/release/bin2csv
```

Releases: pushing a `vX.Y.Z` tag that matches `Cargo.toml` makes GitHub Actions
test and build the Linux and Windows binaries and create a **draft** release
with the archives and `SHA256SUMS`; nothing is public until it is published.

---

<p align="center"><sub>Built by <a href="https://github.com/ajsem1337">ajsem</a> with AI assistance.</sub></p>
