# concatr

`concatr` は、複数のテキストファイル（CSV / TSV / ログ等）を安全かつインタラクティブに結合するための Rust + [ratatui](https://ratatui.rs/) 製 TUI アプリケーションです。

## 主な特徴

- **4 ペイン構成の TUI**: ファイルブラウザ・結合キュー・設定・先頭プレビューを一画面で操作
- **柔軟なファイル収集**: 拡張子フィルタ（プリセット + カンマ区切り自由入力）と、ディレクトリ単位の再帰一括追加（重複自動スキップ）
- **ヘッダ重複除去 & 不一致警告**: 2 ファイル目以降の先頭 N 行を自動スキップし、1 ファイル目とヘッダが異なるファイルには `⚠` で警告表示
- **文字コード自動判定 & 変換**: 先頭ファイルから文字コードを自動判定（UTF-8 / UTF-8 BOM / Shift_JIS / EUC-JP）。出力文字コードは「入力と同じ」をデフォルトとし、任意に変換可能
- **改行コード統一 & 末尾改行補完**: 出力改行コード（LF / CRLF）を指定可能。末尾に改行がないファイルも安全に結合
- **大容量ファイル対応**: ストリーミング読み書き・別スレッド実行（進捗バー＆キャンセル対応）・一時ファイル経由のアトミック置換

## 画面構成

```text
┌─ Header: ◈ concatr │ <Current Dir>                      Queue: 3 (142.5 MB) ┐
├─────────────────────────┬──────────────────────────┬────────────────────────┤
│ 1. File Browser [csv]   │ 2. Merge Queue (3)       │ 3. Settings            │
│   ↩ ..                  │  1. 2026_01.csv  45.0 MB │ Filter Preset ◀ csv ▶  │
│   ▸ 2026/               │  2. 2026_02.csv  52.1 MB │ Custom Ext    csv,tsv  │
│  [✓] 2026_01.csv        │  3. 2026_03.csv ⚠ 45.4MB │ Header Rows  ◀ 1 row ▶ │
│  [✓] 2026_02.csv        │                          │ Input Enc ◀ Auto ... ▶ │
│                         │                          │ Output Enc ◀ Same .. ▶ │
│                         │                          │ Newline    ◀ LF (\n) ▶ │
│                         │                          │ Output Path  .../m.csv │
│                         ├──────────────────────────┴────────────────────────┤
│                         │ 4. Preview (Head) [Shift_JIS]                     │
│                         │ ⚠ Header mismatch detected (1 file(s) differ):    │
│                         │   1 │ id,name,amount                              │
│                         │   2 │ 1001,apple,120                              │
├─────────────────────────┴───────────────────────────────────────────────────┤
│ Footer: [1-4/Tab] Pane  [j/k] Move  [Enter/Space] Open/Select  [m] Merge    │
└─────────────────────────────────────────────────────────────────────────────┘
```

## インストールと起動

### 必要環境
- Rust 1.88 以上（Rust Edition 2024）

### ビルド・実行

```bash
# 開発ビルドでカレントディレクトリを起動
cargo run

# 対象ディレクトリを指定して起動
cargo run -- /path/to/data

# リリースビルド（最適化バイナリ）
cargo build --release
./target/release/concatr /path/to/data

# ローカル環境へインストール
cargo install --path .
concatr /path/to/data
```

## クイックスタート

1. `concatr ./data` で対象ディレクトリを開きます。
2. **File Browser**（ペイン `1`）でファイルにカーソルを合わせて `Space` で追加します（フォルダ上で `a` を押すとサブディレクトリごと再帰追加）。
3. `2` を押して **Merge Queue** へ移動し、`J` / `K` で結合順序を調整します。
4. `3` を押して **Settings** でヘッダ行数・文字コード・改行コード・出力パスを調整します。
5. **Preview**（ペイン `4`）で文字化けやヘッダ不一致警告（`⚠`）がないことを確認します。
6. `m` を押して結合を実行します（ヘルプは `?`、終了は `q`）。

## ドキュメント

`concatr` のドキュメントは [Diátaxis フレームワーク](https://diataxis.fr/) に沿って整理されています。

### エンドユーザー向け
- **[Tutorial: はじめての CSV 結合](docs/tutorials/getting-started.md)** — サンプルデータを使って最初の結合を完了するまでのステップバイステップガイド
- **[How-to Guides: 目的別ワークフロー集](docs/how-to/common-workflows.md)** — Shift_JIS→UTF-8 変換、再帰一括追加、ヘッダ不一致対応、大容量ファイル結合などのレシピ
- **[Reference: CLI・キーバインド・仕様リファレンス](docs/reference/cli-and-keybindings.md)** — 全キーバインド、設定項目、対応文字コード・BOM・安全ガードの完全一覧

### 開発者向け
- **[How-to Guide: CI / リリース運用ガイド](docs/how-to/ci-and-release.md)** — GitHub Actions（CI / マルチプラットフォームバイナリ自動配布）の構成とリリース手順
- **[Explanation: アーキテクチャと設計判断](docs/explanation/architecture.md)** — TEA 構成、`core/`・`ui/` の責務分離、ストリーミング結合の仕組み
- **[Explanation: デザインシステム（Tokyo Night）](docs/explanation/design-system.md)** — Penpot `Ratatui TUI Design Kit` と `src/theme.rs` の対応関係
