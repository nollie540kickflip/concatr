# CI / リリース運用ガイド（GitHub Actions）

`concatr` の GitHub Actions ワークフロー（CI 品質チェック・バージョンごとのマルチプラットフォームバイナリ自動配布）の構成と、リリース手順をまとめたガイドです。

---

## 1. ワークフロー一覧

| ワークフロー | ファイル | トリガー | 役割 |
| :--- | :--- | :--- | :--- |
| **CI** | [`.github/workflows/ci.yml`](../../.github/workflows/ci.yml) | `master` / `main` への `push`、すべての `pull_request` | フォーマット・Clippy・単体テストの自動検証 |
| **Release** | [`.github/workflows/release.yml`](../../.github/workflows/release.yml) | `v*` 形式のタグ `push`（例: `v0.1.0`） | 3 OS 向けバイナリの並列ビルド・チェックサム生成・GitHub Releases 公開 |

---

## 2. CI（継続的インテグレーション）の内容

`ci.yml` は `ubuntu-latest` 上で以下のチェックを自動実行します。同一ブランチ・PR への連続 push 時は古い実行が自動キャンセルされます（`concurrency.cancel-in-progress: true`）。

1. **フォーマット検証**: `cargo fmt --all -- --check`
2. **静的解析（警告ゼロ）**: `cargo clippy --all-targets --all-features --locked -- -D warnings`
3. **単体テスト**: `cargo test --locked`

> **キャッシュ**: `Swatinem/rust-cache@v2` により依存クレートのビルドキャッシュを再利用しています。
> **`--locked` の注意**: `Cargo.toml` を変更した際は、ローカルで `cargo check` や `cargo test` を実行して `Cargo.lock` も一緒にコミットしてください。

---

## 3. リリース手順（新バージョンのバイナリ公開）

### 3.1 リリース前チェック（ローカル）

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
```

### 3.2 バージョン更新とタグの push

1. `Cargo.toml` の `version` を更新します（例: `0.1.0` → `0.2.0`）。
2. `Cargo.lock` を最新化するため `cargo check` を実行します。
3. 変更をコミットして `master` へ push します。
4. タグを作成して push します。

```bash
git tag v0.2.0
git push origin v0.2.0
```

タグを push すると `release.yml` が自動起動し、完了後に GitHub の **Releases** ページへ新バージョンが公開されます。

---

## 4. 自動生成されるリリース成果物

`release.yml` は以下の 3 ターゲットを並列ビルドし、実行バイナリと `README.md` を同梱したアーカイブおよび `SHA256SUMS.txt` を GitHub Releases に添付します（リリースノートもコミット履歴から自動生成されます）。

| OS / ランナー | Rust ターゲット | 成果物ファイル名 |
| :--- | :--- | :--- |
| macOS (Apple Silicon) / `macos-latest` | `aarch64-apple-darwin` | `concatr-<tag>-aarch64-apple-darwin.tar.gz` |
| Linux (x86_64) / `ubuntu-latest` | `x86_64-unknown-linux-gnu` | `concatr-<tag>-x86_64-unknown-linux-gnu.tar.gz` |
| Windows (x86_64) / `windows-latest` | `x86_64-pc-windows-msvc` | `concatr-<tag>-x86_64-pc-windows-msvc.zip` |
| チェックサム | — | `SHA256SUMS.txt` |

### ダウンロードしたバイナリの整合性検証例

```bash
# macOS
shasum -a 256 -c SHA256SUMS.txt --ignore-missing

# Linux
sha256sum -c SHA256SUMS.txt --ignore-missing
```

---

## 5. トラブルシューティング

### タグ push 後にリリースビルドが失敗し、修正してやり直したい場合

修正コミットを `master` へ push したあと、既存タグを最新コミットへ付け直して強制 push します。

```bash
git tag -f v0.1.0
git push -f origin v0.1.0
```

### `Cargo.lock` 不整合で `--locked` が失敗する場合

ローカルで `cargo check`（または `cargo test`）を実行して `Cargo.lock` を更新し、コミット＆push してください。

### ランナーイメージの廃止エラーが出た場合

GitHub-hosted ランナーは定期的に古い OS バージョンが廃止されます（例: `macos-14` の廃止）。現在は `macos-latest` / `ubuntu-latest` / `windows-latest` を採用していますが、将来ランナー変更が必要になった場合は [`.github/workflows/release.yml`](../../.github/workflows/release.yml) の `matrix.include[].os` を更新してください。
