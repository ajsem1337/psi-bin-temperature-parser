# BIN temperature logger parser

![Made with AI](https://raw.githubusercontent.com/ajsem1337/ajsem1337/main/assets/made-with-ai.svg)
[![CI](https://img.shields.io/github/actions/workflow/status/ajsem1337/psi-bin-temperature-parser/tests.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=F2C9DC&label=CI&labelColor=161B22)](https://github.com/ajsem1337/psi-bin-temperature-parser/actions/workflows/tests.yml)

`bin2csv` extracts temperature logs to CSV from proprietary `.BIN` files made by data loggers that use
`de c0 ba b0` record markers. One program for Linux and Windows, no runtime dependencies.

## Installation

Download the archive for your system and `SHA256SUMS` from
[GitHub Releases](https://github.com/ajsem1337/psi-bin-temperature-parser/releases).

Linux:

```sh
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf psi-bin-temperature-parser-*-x86_64-linux.tar.gz
```

Windows (PowerShell):

```powershell
Get-FileHash .\psi-bin-temperature-parser-*-x86_64-windows.zip   # compare with SHA256SUMS
Expand-Archive .\psi-bin-temperature-parser-*-x86_64-windows.zip
```

## Usage

```sh
bin2csv DATA.BIN out.csv             # one CSV
bin2csv --split DATA.BIN outprefix   # one CSV per sensor
```

The CSV uses `;` as the separator, a decimal point and UTC times. Existing output files are overwritten.

The record format is inferred, not taken from a vendor specification. Compare the results with known
measurements before relying on them. Columns, exit codes, format and limits: [reference](https://github.com/ajsem1337/psi-bin-temperature-parser/blob/main/docs/reference.md).

## Development

```sh
cargo test
cargo build --release   # target/release/bin2csv
```

Pushing a `vX.Y.Z` tag that matches `Cargo.toml` builds a draft release. Changes: [CHANGELOG.md](CHANGELOG.md).
The Python version stays unmaintained on the
[`legacy-python`](https://github.com/ajsem1337/psi-bin-temperature-parser/tree/legacy-python) branch.

---

<p align="center"><sub>Built by <a href="https://github.com/ajsem1337">ajsem</a> with AI assistance.</sub></p>
