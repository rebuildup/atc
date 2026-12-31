# ABC081 B：サンプルで誤答を見つける

[README](../README.md) の「すぐ試す」で用意した `atcoder` 直下から進めます。この練習にはログインも実際の提出も要りません。[問題文](https://atcoder.jp/contests/abc081/tasks/abc081_b?lang=ja) を自力で解くなら、下の解答例は開かずに `abc081/src/b.rs`（Python なら `abc081/src/b.py`）を編集してください。

## Python（CPython / PyPy）で練習する場合

Rust を入れずに Python で進めるには、最初に runtime を選んで作業場を作ります。

```sh
mkdir atcoder-python && cd atcoder-python
atc init --language python    # PyPy なら --language pypy
atc doctor                    # python-runtime 項目で interpreter と実測版を確認
atc join abc081_b
nvim abc081/src/b.py
atc test abc081/abc081_b
```

`atc init` は `.atc/template.py` を配置し、`join` は `abc081/src/b.py` を生成します。Cargo ファイルは一切作られません。テストは選択した interpreter が各ケースを個別プロセスで実行し、判定・結果の記録・TUI 表示は Rust と同じ契約です。`python` は CPython、`pypy` は PyPy を意味します。同じ `.py` 解答で CPython と PyPy を試し分けるには、TUI で問題を選んで `v` の variant 選択、または CLI で `atc test abc081/abc081_b@pypy` のように runtime を明示します（選択は `.atc/selections.json` に記録され、別 variant の過去の結果とは独立です）。interpreter の場所を runtime 別に変えたいときは `.atc/python.toml` の `[interpreter]` に書きます。以下の Rust の手順は、runtime が `rust`（既定）の解答 variant のものです。

Rust の作業場をそのまま使い、この問題だけ Python で解き直すこともできます。`atc join abc081_b --language python` で `abc081/src/b.py` が追加され（既存の `b.rs` は残ります）、`atc test abc081/abc081_b@python` でその variant だけを試せます。

まだ `join` していない場合だけ、README の手順で `.atc/template.rs` を編集してから B を取得できます。取得済みなら雛形の操作は飛ばしてください。再度 `join` しても既存の解答は置き換わりません。下の解答例は練習用の新しい作業場でだけ使います。

## WA・PASS・WA を読み、失敗した入力だけ試す

<details>
<summary>動作確認用の誤答（解き方のネタバレあり）</summary>

`abc081/src/b.rs` に次の内容を保存します。雛形の目印を残したい場合は `// practice` の下に置きます。nvim で中身を置き換えるなら `ggVG`、`c` の順に押し、入力して `Esc`、`:wq`、`Enter` で保存します。

```rust
fn main() {
    let text = std::io::read_to_string(std::io::stdin()).unwrap();
    let n = text.split_whitespace().skip(1)
        .map(|s| s.parse::<u32>().unwrap().trailing_zeros()).min().unwrap();
    println!("{}", dbg!(n).saturating_sub(1));
}
```

</details>

```sh
atc test abc081/abc081_b
```

初回はビルドが終わるまで待ちます。誤答例ではケース 1 が `WA`、2 が `PASS`、3 が `WA` です。`input` はプログラムに渡した入力、`expected` は期待出力、`stdout` は実際に出した答え、`stderr` はデバッグ出力です。

| ケース | 期待出力 | 実出力 |
| --- | --- | --- |
| `sample_1.in` | `2` | `1` |
| `sample_2.in` | `0` | `0` |
| `sample_3.in` | `8` | `7` |

`PASS with stderr` が案内するコマンドを使うと、成功したケースの `dbg!` も見られます。

```sh
atc test abc081/abc081_b --case 2
```

<details>
<summary>誤答を修正する（ネタバレあり）</summary>

`nvim abc081/src/b.rs` で末尾の `println!` を `println!("{}", dbg!(n));` に変え、`:wq` で保存してエディターを閉じます。同じ端末で `atc test abc081/abc081_b --case 1` を実行します。期待出力と実出力がどちらも `2` なら、エディターでその行を `println!("{}", n);` に直し、再び保存して閉じます。最後に `atc test abc081/abc081_b` を実行し、`3 passed, 0 failed` を確認します。

</details>

自分の解答でも、失敗したケースの `rerun` で修正を確認し、最後は `--case` を外します。出力が長くて省略されたら `full output` の `--json`、成功・失敗をまとめて詳しく見るなら `--verbose` を使います。[CE・RE・TLE などの対処](troubleshooting.md)

端末を二つ使う場合は、どちらも `atcoder` 直下にします。片方で nvim の `:w`、もう片方の [TUI](tui.md) で B を選んで `t`。`Enter` でケースを開き、`Ctrl+D` / `Ctrl+U` で続きを読みます。CLI を使って再試験しても、TUI に結果が反映されます。

## 自作ケースは公式サンプルと別の名前で追加する

練習用ディレクトリの `abc081/cases/b/` に、同じ名前の `.in` と `.out` を一組作ります。`nvim abc081/cases/b/extra.in` で次の 2 行を保存します。

```text
1
8
```

`nvim abc081/cases/b/extra.out` には次の 1 行を保存します。

```text
3
```

`atc test abc081/abc081_b --list` で `extra.in` の番号を確認します。この例では `extra.in` がケース 1 になり、元のケース 1 はケース 2 にずれます。`atc test abc081/abc081_b --case 1` で新しいケースだけ、`atc test abc081/abc081_b` で全 4 件を試せます。

公式サンプルを壊したときは `atc get abc081/abc081_b` で戻し、`--list` で確認します。`extra.in` と `extra.out` は残ります。公式名の `sample_N.in` / `sample_N.out` に書いた独自データは再取得で失われるので、自作ケースには使わないでください。

## atc を介さず直接実行して切り分ける

Python/PyPy の variant では、Cargo の代わりに選択した interpreter で直接実行できます（`abc081` に移動して実行）。

```sh
python3 src/b.py < cases/b/sample_1.in    # CPython。PyPy なら pypy3
```

Rust の variant を持つコンテストは `abc081` が Cargo プロジェクトなので、macOS・Linux のシェルなら次のように実行できます。

```sh
cargo run --locked --quiet --bin b < cases/b/sample_1.in
```

PowerShell では次のように入力を渡します。

```powershell
Get-Content -Raw .\cases\b\sample_1.in | cargo run --locked --quiet --bin b
```

`2` が出ることを確認します。これは一回の実行で、期待出力との比較や atc の結果保存は行いません。

次の問題でも、取得 → 編集 → 失敗したケースだけ再試験 → 全件再試験の順で進められます。実際に送るときだけ [提出前の確認](browser.md) に進んでください。
