# Changelog

## 1.0.0 — 2026-12-07

`bin2csv` is one Rust program instead of three Python scripts. Python is no
longer needed; prebuilt binaries for Linux and Windows (x86_64) come with each
GitHub Release and its `SHA256SUMS`.

### Changed

- `bin2csv DATA.BIN out.csv` replaces `bin2csv.py`, and
  `bin2csv --split DATA.BIN outprefix` replaces `bin2csv_split.py`. Parsing,
  record filters, sorting, file names, exit codes and the CSV columns,
  separator and line endings are unchanged.
- `temp_c` is written as the logger's 32-bit value with the fewest digits that
  read back as the same value: `21.3` instead of `21.299999237060547`, `21`
  instead of `21.0`, and plain decimals instead of exponents (`0.00001` instead
  of `9.999999747378752e-06`). No precision is lost.
- File and path error messages are worded differently.

## Python scripts

The earlier Python version is kept, unmaintained, on the
[`legacy-python`](https://github.com/ajsem1337/psi-bin-temperature-parser/tree/legacy-python) branch.
