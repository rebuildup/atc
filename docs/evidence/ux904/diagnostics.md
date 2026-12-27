# 実効版と復旧経路

時刻は各端末の記録開始からの経過秒。各節は凍結版 B → 一時統合版 A の順。表示内容は端末出力を復元し、アカウント・端末名を匿名化したもの。

## Windows：明示 override

Bchecks +7.51 秒

```text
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
UX>
```

Achecks +7.54 秒

```text
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41002 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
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
UX>
```

## contest の override

Bchecks +8.44 秒

```text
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
UX> cd abc081
UX>
```

Achecks +11.19 秒

```text
HAIN selects 1.100.0; unset the override and run atc doctor
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> atc test --prepare --dependencies-only
Compile collection dependencies; on success: atc join <contest>
error: C:\Users\guest\atc-ux904\uxA\.atc\cache\prepare-1t9Lxz\package requires Rust 1.89.0, but RUSTUP_TOOLCHAIN selects
 1.100.0; unset the override and run atc doctor
UX> cd abc081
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
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.100.0, rustc 1.100.0; C:\Users\guest\atc-ux904\uxA\abc081 requires Rust 1.89.0, but RUSTUP_TOOLCHAIN selects 1.100.0; u
nset the override and run atc doctor
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

## contest の正常系

Bchecks +12.97 秒

```text
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.100.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTUP_TOOLCHAIN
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
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

Achecks +16.57 秒

```text
oml (checked at Unix 1798341131)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.100.0, rustc 1.100.0; C:\Users\guest\atc-ux904\uxA\abc081 requires Rust 1.89.0, but RUSTUP_TOOLCHAIN selects 1.100.0; u
nset the override and run atc doctor
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTUP_TOOLCHAIN
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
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
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

## RUSTC 不一致

Bchecks +16.02 秒

```text
oml (checked at Unix 1798340893)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> $env:RUSTC=(rustup which --toolchain 1.100.0-x86_64-pc-windows-msvc rustc)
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
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

Achecks +20.76 秒

```text
oml (checked at Unix 1798341131)
ok   rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.89.0
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> $env:RUSTC=(rustup which --toolchain 1.100.0-x86_64-pc-windows-msvc rustc)
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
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
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

## JSON

Bchecks +23.61 秒

```text
ok   project    C:\Users\guest\atc-ux904\uxB
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41001 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTC
UX> cd ..
UX> atc test --prepare --dependencies-only --json
{
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 6348,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX>
```

Achecks +26.00 秒

```text
ok   project    C:\Users\guest\atc-ux904\uxA
ok   workspace  1 contest package(s)
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41002 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTC
UX> cd ..
UX> atc test --prepare --dependencies-only --json
{
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 3873,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX>
```

## リダイレクト

Bchecks +28.27 秒

```text
ok   config     C:\Users\guest\atc-ux904\uxB\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41001 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxB\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798340893)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxB\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTC
UX> cd ..
UX> atc test --prepare --dependencies-only --json
{
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 6348,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 4459 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX>
```

Achecks +28.82 秒

```text
ok   config     C:\Users\guest\atc-ux904\uxA\.atc\config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41002 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\uxA\.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341131)
FAIL rust-environment abc081 (C:\Users\guest\atc-ux904\uxA\abc081): official 1.89.0, requested 1.89.0, effective Cargo 1
.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   rust-dependencies 68 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> Remove-Item Env:RUSTC
UX> cd ..
UX> atc test --prepare --dependencies-only --json
{
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 3873,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 2381 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX>
```

## 3.2.0 由来の非管理 contest・再検査

Bchecks +31.27 秒

```text
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 6348,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 4459 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX> cd ../legacyB
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX>
```

Achecks +31.28 秒

```text
  "artifacts": {
    "fresh": 173,
    "rebuilt": 0
  },
  "dependencies_only": true,
  "elapsed_ms": 3873,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 2381 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX> cd ../legacyA
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX>
```

## workspace 外

Bchecks +32.34 秒

```text
  },
  "dependencies_only": true,
  "elapsed_ms": 6348,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 4459 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX> cd ../legacyB
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> cd ..
UX> atc test --prepare --dependencies-only
error: not inside an atc workspace (C:\Users\guest\atc-ux904); run `atc init` first
UX>
```

Achecks +31.80 秒

```text
  },
  "dependencies_only": true,
  "elapsed_ms": 3873,
  "note": null,
  "profile": "dev",
  "target": "competition dependencies for Rust 1.89.0 (verified cache)"
}
UX> atc test --prepare --dependencies-only 2> progress.txt > result.txt; Get-Content progress.txt,result.txt
prepared competition dependencies for Rust 1.89.0 (verified cache) (dev) in 2381 ms ﾂｷ Cargo fresh 173 ﾂｷ rebuilt 0
UX> cd ../legacyA
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash                                                                   Path
---------       ----                                                                   ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA22A4       C:\Users\guest\atc-ux904\lega...


UX> cd ..
UX> atc test --prepare --dependencies-only
error: not inside an atc workspace (C:\Users\guest\atc-ux904); run `atc init` first
UX>
```

## 未導入と toolchain 一覧

Bchecks +36.25 秒

```text
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
UX> "toolchain = `"1.88.1`"" | Set-Content .atc/rust.toml -Encoding Ascii
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\bin\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\missingB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\missingB\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\missingB\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\missingB): official 1.89.0, requested 1.88.1, effective Cargo
 1.100.0, rustc 1.100.0; required Rust toolchain is unavailable; run rustup toolchain install 1.88.1
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> rustup toolchain list
stable-x86_64-pc-windows-gnu
stable-x86_64-pc-windows-msvc
1.89.0-x86_64-pc-windows-gnu
1.89.0-x86_64-pc-windows-msvc
1.100.0-x86_64-pc-windows-gnu (active, default)
1.100.0-x86_64-pc-windows-msvc
1.100.1-x86_64-pc-windows-msvc
UX>
```

Achecks +34.91 秒

```text
  atc extension      export the browser extension for login
  .atc/template.rs   edit your solution template before joining
  atc test --prepare --dependencies-only   compile dependencies here before a contest
UX> "toolchain = `"1.88.1`"" | Set-Content .atc/rust.toml -Encoding Ascii
UX> atc doctor
ok   binary     C:\Users\guest\atc-ux904\audit2\target\debug\atc.exe (on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    default browser
ok   project    C:\Users\guest\atc-ux904\missingA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     C:\Users\guest\atc-ux904\missingA\.atc\config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  C:\Users\guest\atc-ux904\missingA\.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (C:\Users\guest\atc-ux904\missingA): official 1.89.0, requested 1.88.1, effective Cargo
 unverified, rustc unverified; required Rust toolchain is unavailable; run rustup toolchain install 1.88.1
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> rustup toolchain list
stable-x86_64-pc-windows-gnu
stable-x86_64-pc-windows-msvc
1.89.0-x86_64-pc-windows-gnu
1.89.0-x86_64-pc-windows-msvc
1.100.0-x86_64-pc-windows-gnu (active, default)
1.100.0-x86_64-pc-windows-msvc
1.100.1-x86_64-pc-windows-msvc
UX>
```

## macOS：collection

Bmac +5.69 秒

```text
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
UX> rustc -Vv
rustc 1.100.0 (0ef1bc386 2026-11-09)
binary: rustc
commit-hash: 0ef1bc386059596dada8fb65b50425aab2ea637a
commit-date: 2026-11-09
host: aarch64-apple-darwin
release: 1.100.0
LLVM version: 23.1.5
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/macbase/atc (not on PATH); conflicting `atc` in PATH: /Users/gues
t/.cargo/bin/atc, /Users/guest/.local/share/mise/shims/atc
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macB): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

Amac +4.86 秒

```text
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
  .atc/template.rs   edit your solution template before joining
  atc test --prepare --dependencies-only   compile dependencies here before a contest
UX> rustc -Vv
rustc 1.100.0 (0ef1bc386 2026-11-09)
binary: rustc
commit-hash: 0ef1bc386059596dada8fb65b50425aab2ea637a
commit-date: 2026-11-09
host: aarch64-apple-darwin
release: 1.100.0
LLVM version: 23.1.5
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/mac-atc (not on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
ok   rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macA): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

## macOS：override

Bmac +8.53 秒

```text
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macB): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> RUSTUP_TOOLCHAIN=1.100.0 atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/macbase/atc (not on PATH); conflicting `atc` in PATH: /Users/gues
t/.cargo/bin/atc, /Users/guest/.local/share/mise/shims/atc
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macB): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuration
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

Amac +7.65 秒

```text
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
ok   rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macA): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.89.0, rustc 1.89.0
ok   network    https://atcoder.jp
doctor: all required checks passed
UX> RUSTUP_TOOLCHAIN=1.100.0 atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/mac-atc (not on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macA): official 1.89.0, requested 1.89.0, effec
tive Cargo 1.100.0, rustc 1.100.0; /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/cache/doctor-KTLxm0/package requires
 Rust 1.89.0, but RUSTUP_TOOLCHAIN selects 1.100.0; unset the override and run atc doctor
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

## macOS：未導入

Bmac +11.02 秒

```text
error: doctor found failures
UX> echo 'toolchain = "1.88.1"' > .atc/rust.toml
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/macbase/atc (not on PATH); conflicting `atc` in PATH: /Users/gues
t/.cargo/bin/atc, /Users/guest/.local/share/mise/shims/atc
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macB
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macB): official 1.89.0, requested 1.88.1, effec
tive Cargo 1.100.0, rustc 1.100.0; required Rust toolchain is unavailable; run rustup toolchain install 1.88.1
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> rustup toolchain list
stable-aarch64-apple-darwin (default)
nightly-2026-11-25-aarch64-apple-darwin
1.85.0-aarch64-apple-darwin
1.88.0-aarch64-apple-darwin
1.89.0-aarch64-apple-darwin
1.90.0-aarch64-apple-darwin
1.100.0-aarch64-apple-darwin (active)
1.100.1-aarch64-apple-darwin
UX>
```

Amac +10.44 秒

```text
doctor: fix FAIL rows above
error: doctor found failures
UX> echo 'toolchain = "1.88.1"' > .atc/rust.toml
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/mac-atc (not on PATH)
ok   cargo      cargo 1.100.0 (3acc79c0c 2026-11-05)
ok   rustc      rustc 1.100.0 (0ef1bc386 2026-11-09)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macA
warn workspace  no contest packages yet; run `atc join <contest>`
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
warn bridge     no bridge.json yet
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
warn rust-official Rust/Cargo 1.89.0 is the last known value (bundled snapshot, https://img.atcoder.jp/file/language-upd
ate/2025-10/088-1-82-0_rustc.toml); run atc doctor --sync-rust
FAIL rust-environment collection (/Users/guest/work/atc/.tmp/runs/ux904b/macA): official 1.89.0, requested 1.88.1, effec
tive Cargo unverified, rustc unverified; required Rust toolchain is unavailable; run rustup toolchain install 1.88.1
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> rustup toolchain list
stable-aarch64-apple-darwin (default)
nightly-2026-11-25-aarch64-apple-darwin
1.85.0-aarch64-apple-darwin
1.88.0-aarch64-apple-darwin
1.89.0-aarch64-apple-darwin
1.90.0-aarch64-apple-darwin
1.100.0-aarch64-apple-darwin (active)
1.100.1-aarch64-apple-darwin
UX>
```

## macOS：contest

Bmac +19.87 秒

```text
UX> cd abc081
UX> rustc -Vv
rustc 1.89.0 (29483883e 2025-08-04)
binary: rustc
commit-hash: 29483883eed69d5fb4db01964cdf2af4d86e9cb2
commit-date: 2025-08-04
host: aarch64-apple-darwin
release: 1.89.0
LLVM version: 20.1.7
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/macbase/atc (not on PATH); conflicting `atc` in PATH: /Users/gues
t/.cargo/bin/atc, /Users/guest/.local/share/mise/shims/atc
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macB
ok   workspace  1 contest package(s)
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc/config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41000 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341569)
ok   rust-environment abc081 (/Users/guest/work/atc/.tmp/runs/ux904b/macB/abc081): official 1.89.0, requested 1.89.0, ef
fective Cargo 1.89.0, rustc 1.89.0
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

Amac +23.22 秒

```text
after editing, run: atc test abc081/abc081_b
UX> cd abc081
UX> rustc -Vv
rustc 1.89.0 (29483883e 2025-08-04)
binary: rustc
commit-hash: 29483883eed69d5fb4db01964cdf2af4d86e9cb2
commit-date: 2025-08-04
host: aarch64-apple-darwin
release: 1.89.0
LLVM version: 20.1.7
UX> atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/mac-atc (not on PATH)
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macA
ok   workspace  1 contest package(s)
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41000 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341604)
ok   rust-environment abc081 (/Users/guest/work/atc/.tmp/runs/ux904b/macA/abc081): official 1.89.0, requested 1.89.0, ef
fective Cargo 1.89.0, rustc 1.89.0
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: all required checks passed
UX>
```

## macOS：RUSTC 不一致

Bmac +26.00 秒

```text
fective Cargo 1.100.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configurati
on
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> RUSTC=$(rustup which --toolchain 1.100.0 rustc) atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/macbase/atc (not on PATH); conflicting `atc` in PATH: /Users/gues
t/.cargo/bin/atc, /Users/guest/.local/share/mise/shims/atc
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macB
ok   workspace  1 contest package(s)
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc/config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41000 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macB/.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341569)
FAIL rust-environment abc081 (/Users/guest/work/atc/.tmp/runs/ux904b/macB/abc081): official 1.89.0, requested 1.89.0, ef
fective Cargo 1.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuratio
n
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

Amac +30.34 秒

```text
FAIL rust-environment abc081 (/Users/guest/work/atc/.tmp/runs/ux904b/macA/abc081): official 1.89.0, requested 1.89.0, ef
fective Cargo 1.100.0, rustc 1.100.0; /Users/guest/work/atc/.tmp/runs/ux904b/macA/abc081 requires Rust 1.89.0, but RUSTU
P_TOOLCHAIN selects 1.100.0; unset the override and run atc doctor
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX> RUSTC=$(rustup which --toolchain 1.100.0 rustc) atc doctor
warn binary     /Users/guest/work/atc/.tmp/runs/ux904b/mac-atc (not on PATH)
ok   cargo      cargo 1.89.0 (c24e10642 2025-06-23)
ok   rustc      rustc 1.89.0 (29483883e 2025-08-04)
ok   browser    Google Chrome
ok   project    /Users/guest/work/atc/.tmp/runs/ux904b/macA
ok   workspace  1 contest package(s)
ok   config     /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc/config.json
warn session    not logged in (run `atc login`)
ok   bridge     127.0.0.1:41000 configured
warn extension  not exported (run `atc extension`)
ok   state-dir  /Users/guest/work/atc/.tmp/runs/ux904b/macA/.atc writable
ok   rust-official Rust/Cargo 1.89.0 verified via https://img.atcoder.jp/file/language-update/2025-10/088-1-82-0_rustc.t
oml (checked at Unix 1798341604)
FAIL rust-environment abc081 (/Users/guest/work/atc/.tmp/runs/ux904b/macA/abc081): official 1.89.0, requested 1.89.0, ef
fective Cargo 1.89.0, rustc 1.100.0; check RUSTUP_TOOLCHAIN, directory overrides, PATH and Cargo's compiler configuratio
n
ok   rust-dependencies 0 configured direct dependencies
ok   rust-lock  resolved packages match the selected environment
ok   rust-cache locked dependencies are available offline
ok   network    https://atcoder.jp
doctor: fix FAIL rows above
error: doctor found failures
UX>
```

## macOS：全件再試験

Bmac +32.38 秒

```text
  expected: 8
  stdout: 7
  stderr: [src/b.rs:1:183] m = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
1 passing case(s) wrote stderr. Use --case N or --verbose to see it.
1 passed, 2 failed
build 1150 ms · run 296 ms · total 1483 ms
error: some cases failed
UX> atc test b --case 2
PASS abc081/b  case 2 (sample_2.in)  116ms

abc081/b case 2 (sample_2.in)
  input:
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src/b.rs:1:183] m = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 297 ms · run 129 ms · total 460 ms
UX> sed -i '' 's/.saturating_sub(1)//' src/b.rs
UX> atc test b
PASS abc081/b  case 1 (sample_1.in)  254ms
PASS abc081/b  case 2 (sample_2.in)  248ms
PASS abc081/b  case 3 (sample_3.in)  243ms
3 passing case(s) wrote stderr. Use --case N or --verbose to see it.
3 passed, 0 failed
build 1362 ms · run 275 ms · total 1686 ms
UX>
```

Amac +36.34 秒

```text
  stderr: [src/b.rs:1:183] m = 8
  rerun: atc test abc081/abc081_b --case 3
  full output: atc test abc081/abc081_b --case 3 --json
PASS with stderr: atc test abc081/abc081_b --case 2
1 passed, 2 failed
build 1442 ms · run 310 ms · total 1788 ms
error: some cases failed
UX> atc test b --case 2
PASS abc081/abc081_b  case 2 (sample_2.in)  105ms

abc081/abc081_b case 2 (sample_2.in)
  input:
    4
    5 6 8 10
  expected: 0
  stdout: 0
  stderr: [src/b.rs:1:183] m = 0
  rerun: atc test abc081/abc081_b --case 2
  full output: atc test abc081/abc081_b --case 2 --json
1 passed, 0 failed
build 370 ms · run 115 ms · total 519 ms
UX> sed -i '' 's/.saturating_sub(1)//' src/b.rs
UX> atc test b
PASS abc081/abc081_b  case 1 (sample_1.in)  284ms
PASS abc081/abc081_b  case 2 (sample_2.in)  275ms
PASS abc081/abc081_b  case 3 (sample_3.in)  265ms
PASS with stderr: atc test abc081/abc081_b --case 1
PASS with stderr: atc test abc081/abc081_b --case 2
PASS with stderr: atc test abc081/abc081_b --case 3
3 passed, 0 failed
build 1183 ms · run 315 ms · total 1549 ms
UX>
```
