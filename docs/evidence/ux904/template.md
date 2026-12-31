# 非管理環境に手を加えず別の作業場所で再開

時刻は各端末の記録開始からの経過秒。各節は凍結版 B → 一時統合版 A の順。表示内容は端末出力を復元し、アカウント・端末名を匿名化したもの。

## 旧環境を検査、新規作成

Btemplate +2.29 秒

```text
80,24
UX> cd ../legacyB
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> cd ..
UX> atc init freshB
initialized atc workspace at freshB
from the workspace directory:
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
UX>
```

Atemplate +12.00 秒

```text
80,24
UX> cd ../legacyA
UX> atc doctor --inspect-rust --rust-contest abc081
abc081: no atc management record
UX> cd ..
UX> atc init freshA
initialized atc workspace at freshA
from the workspace directory:
  atc doctor          check your setup
  atc join abc350_a   start a practice problem without signing in
  atc extension      export the browser extension for login
  .atc/template.rs   edit your solution template before joining
  atc test --prepare --dependencies-only   compile dependencies here before a co
ntest
UX>
```

## 雛形の保存

Btemplate +7.63 秒

```text
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
~
~
~
~
~
~
~
~
~
~
~
~
~
~
 @lab-win  .atc/template.rs [+]                               1,25           All
".atc/template.rs" [unix] 8L, 206B written
```

Atemplate +17.04 秒

```text
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
~
~
~
~
~
~
~
~
~
~
~
~
~
~
 @lab-win  .atc/template.rs [+]                               1,25           All
".atc/template.rs" [unix] 8L, 206B written
```

## 別のシェルで参加し雛形の印を確認

Bjoin +4.93 秒

```text
80,24
UX> cd ../freshB
UX> atc join abc081_b
using the bundled Rust environment pinned in .atc/rust.toml
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX>
```

Ajoin +6.43 秒

```text
80,24
UX> cd ../freshA
UX> atc join abc081_b
using the bundled Rust environment pinned in .atc/rust.toml
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX>
```

## ソースのコンパイル中

Bjoin +5.08 秒

```text
80,24
UX> cd ../freshB
UX> atc join abc081_b
using the bundled Rust environment pinned in .atc/rust.toml
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX> atc test abc081/abc081_b --prepare
```

Ajoin +6.93 秒

```text
80,24
UX> cd ../freshA
UX> atc join abc081_b
using the bundled Rust environment pinned in .atc/rust.toml
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX> atc test abc081/abc081_b --prepare
Compile solution abc081/abc081_b; on success: atc test <problem>
⠙ waiting (progress unavailable) (0.1s)
```

## 完了・旧環境に戻りハッシュを確認

Bjoin +32.98 秒

```text
joined abc081_b (https://atcoder.jp/contests/abc081/tasks/abc081_b) → edit abc08
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX> atc test abc081/abc081_b --prepare
prepared abc081/b (dev) in 26294 ms
UX> cd ../legacyB
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash
---------       ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA...


UX>
```

Ajoin +25.11 秒

```text
1\src\b.rs
1 problem(s) ready
after editing, run: atc test abc081/abc081_b
UX> Get-Content abc081/src/b.rs
// local contest template
use std::io::{self, Read};

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    // TODO: read the problem input and solve it.
}
UX> atc test abc081/abc081_b --prepare
Compile solution abc081/abc081_b; on success: atc test <problem>
prepared abc081/b (dev) in 16323 ms
UX> cd ../legacyA
UX> Get-FileHash abc081/Cargo.toml

Algorithm       Hash
---------       ----
SHA256          ACA975ADED27F04CCD89F32134C9226BA975DE147D640DE5C6B92DB26FAA...


UX>
```
