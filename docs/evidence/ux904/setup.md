# 初回案内と準備

時刻は各端末の記録開始からの経過秒。各節は凍結版 B → 一時統合版 A の順。表示内容は端末出力を復元し、アカウント・端末名を匿名化したもの。

## init 直後

Bsetup +5.83 秒

```text
80,24
UX> atc init
initialized atc workspace at C:\Users\guest\atc-ux904\uxB
from the workspace directory:
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
UX>
```

Asetup +2.93 秒

```text
80,24
UX> atc init
initialized atc workspace at C:\Users\guest\atc-ux904\uxA
from the workspace directory:
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
  .atc/template.rs   edit your solution template before joining
  atc test --prepare --dependencies-only   compile dependencies here before a co
ntest
UX>
```

## 既定は 1.100.0、要求は 1.89.0

Bsetup +9.76 秒

```text
UX> rustup show active-toolchain
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0
, requested 1.89.0, effective Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHA
IN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

Asetup +4.92 秒

```text
  atc test --prepare --dependencies-only   compile dependencies here before a co
ntest
UX> rustup show active-toolchain
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
ok   rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0
, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

## コンパイル開始直後

Bsetup +9.81 秒

```text
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0
, requested 1.89.0, effective Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHA
IN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
```

Asetup +5.99 秒

```text
UX> rustup show active-toolchain
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
ok   rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0
, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> atc test --prepare --dependencies-only
Compile collection dependencies; on success: atc join <contest>
⠦ waiting (progress unavailable) (0.6s)
```

## 待機中（両端末の開始から約100秒）

Bsetup +9.81 秒

```text
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0
, requested 1.89.0, effective Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHA
IN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
```

Asetup +99.91 秒

```text
UX> rustup show active-toolchain
1.100.0-x86_64-pc-windows-gnu (default)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
ok   rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0
, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> atc test --prepare --dependencies-only
Compile collection dependencies; on success: atc join <contest>
⠇ waiting (progress unavailable) (1m34s)
```

## 初回完了

Bsetup +197.93 秒

```text
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0
, requested 1.89.0, effective Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHA
IN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 1879
15 ms · Cargo fresh 0 · rebuilt 173
UX>
```

Asetup +209.17 秒

```text
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot,
https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.toml); run
atc doctor --sync-rust
ok   rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0
, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> atc test --prepare --dependencies-only
Compile collection dependencies; on success: atc join <contest>
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 2036
77 ms · Cargo fresh 0 · rebuilt 173
UX>
```

## 参加・実効 MSVC

Bsetup +201.40 秒

```text
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 1879
15 ms · Cargo fresh 0 · rebuilt 173
UX> atc join abc081_a
official Rust 1.89.0 verified for abc081: https://img.atcoder.jp/file/language-u
pdate/2025-10/088-1-82-0_rustc.toml
joined abc081_a (https://atcoder.jp/contests/abc081/tasks/abc081_a) → edit abc08
1\src\a.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_a
UX> atc join abc081_b
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> cd abc081
UX> rustc -Vv
rustc 1.89.0 (29483883e 2025-08-04)
binary: rustc
commit-hash: 29483883eed69d5fb4db01964cdf2af4d86e9cb2
commit-date: 2025-08-04
host: x86_64-pc-windows-msvc
release: 1.89.0
LLVM version: 20.1.7
UX>
```

Asetup +212.26 秒

```text
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 2036
77 ms · Cargo fresh 0 · rebuilt 173
UX> atc join abc081_a
official Rust 1.89.0 verified for abc081: https://img.atcoder.jp/file/language-u
pdate/2025-10/088-1-82-0_rustc.toml
joined abc081_a (https://atcoder.jp/contests/abc081/tasks/abc081_a) → edit abc08
1\src\a.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_a
UX> atc join abc081_b
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> cd abc081
UX> rustc -Vv
rustc 1.89.0 (29483883e 2025-08-04)
binary: rustc
commit-hash: 29483883eed69d5fb4db01964cdf2af4d86e9cb2
commit-date: 2025-08-04
host: x86_64-pc-windows-msvc
release: 1.89.0
LLVM version: 20.1.7
UX>
```

## contest 内で同じ引数

Bsetup +205.67 秒

```text
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41001 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/la
nguage-update/2025-10/088-1-82-0_rustc.toml (checked at Unix 1798340893)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.8
9.0, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> atc test --prepare --dependencies-only
fetched dependencies for C:\Users\guest\atc-ux904\uxB\abc081 in 852 ms
UX>
```

Asetup +219.07 秒

```text
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41002 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/la
nguage-update/2025-10/088-1-82-0_rustc.toml (checked at Unix 1798341131)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.8
9.0, requested 1.89.0, effective Cargo 1.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> atc test --prepare --dependencies-only
Fetch only (no build): C:\Users\guest\atc-ux904\uxA\abc081; on success: atc test
 <problem> --prepare
fetched dependencies for C:\Users\guest\atc-ux904\uxA\abc081 in 1008 ms
UX>
```

## 失敗時

Bchecks +8.00 秒

```text
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0, requested 1.89.0, effective Cargo 1.10
0.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> $env:RUSTUP_TOOLCHAIN="1.100.0-x86_64-pc-windows-msvc"
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxB
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41001 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxB): official 1.89.0, requested 1.89.0, effective Cargo 1.10
0.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
error: C:\Users\guest\atc-ux904\uxB\.atc\cache\prepare-IXxdZZ\package requires Rust 1.89.0, but RUSTUP_TOOLCHAIN selects
 1.100.0; unset the override and run atc doctor
UX>
```

Achecks +8.19 秒

```text
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
ok   rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0, requested 1.89.0, effective Cargo 1.89
.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> $env:RUSTUP_TOOLCHAIN="1.100.0-x86_64-pc-windows-msvc"
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\uxA
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41002 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
FAIL rust-environment collection (C:\Users\guest\atc-ux904\uxA): official 1.89.0, requested 1.89.0, effective Cargo 1.10
0.0, rustc 1.100.0; C:\Users\guest\atc-ux904\uxA\.atc\cache\doctor-X2KxJK\package requires Rust 1.89.0, but RUSTUP_TOOLC
HAIN selects 1.100.0; unset the override and run atc doctor
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
Compile collection dependencies; on success: atc join <contest>
error: C:\Users\guest\atc-ux904\uxA\.atc\cache\prepare-1t9Lxz\package requires Rust 1.89.0, but RUSTUP_TOOLCHAIN selects
 1.100.0; unset the override and run atc doctor
UX>
```
