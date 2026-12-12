# デザインシステム（Tokyo Night / Penpot 準拠）

`concatr` の配色・枠線・モーダル・状態表現は、Penpot プロジェクト **`Ratatui TUI Design Kit`（Tokyo Night）** のデザイントークンをそのまま Rust 定数へマッピングして実装しています。

UI を改修・拡張する際は、ハードコードされた色（`Color::White` 等）を使わず、必ず [`src/theme.rs`](../../src/theme.rs) のトークンとヘルパーを使用してください。

---

## 1. カラートークン対応表

Penpot `01_Tokens & Colors` と `src/theme.rs` の 1 対 1 対応です。

| Penpot Token | Hex | `src/theme.rs` 定数 | `Color::Rgb` | 用途 |
| :--- | :--- | :--- | :--- | :--- |
| `bg.terminal` | `#1A1B26` | `BG_TERMINAL` | `Color::Rgb(26, 27, 38)` | 端末全体・各ペインの基本背景 |
| `bg.surface` | `#24283B` | `BG_SURFACE` | `Color::Rgb(36, 40, 59)` | モーダル背景・警告バナー・非フォーカス選択行 |
| `bg.highlight` | `#2F3549` | `BG_HIGHLIGHT` | `Color::Rgb(47, 53, 73)` | フォーカス中の選択行・Gauge 背景 |
| `bg.titlebar` | `#16161E` | `BG_TITLEBAR` | `Color::Rgb(22, 22, 30)` | Header バー・Footer バー背景 |
| `border.default` | `#414868` | `BORDER_DEFAULT` | `Color::Rgb(65, 72, 104)` | 非フォーカスペインの枠線・区切り文字 |
| `border.focused` | `#7AA2F7` | `BORDER_FOCUSED` | `Color::Rgb(122, 162, 247)` | フォーカス中ペインの枠線 |
| `fg.primary` | `#C0CAF5` | `FG_PRIMARY` | `Color::Rgb(192, 202, 245)` | 主要テキスト・キュー内ファイル名 |
| `fg.secondary` | `#A9B1D6` | `FG_SECONDARY` | `Color::Rgb(169, 177, 214)` | 補助テキスト・プレビュー本文 |
| `fg.muted` | `#565F89` | `FG_MUTED` | `Color::Rgb(86, 95, 137)` | ヒント・ラベル・行番号・ファイルサイズ・Empty 状態 |
| `accent.blue` | `#7AA2F7` | `ACCENT_BLUE` | `Color::Rgb(122, 162, 247)` | アプリタイトル・フォーカス見出し・プレビューヘッダ行 |
| `accent.cyan` | `#7DCFFF` | `ACCENT_CYAN` | `Color::Rgb(125, 207, 255)` | キーバインド表示・設定値・ステータス通知 |
| `accent.green` | `#9ECE6A` | `ACCENT_GREEN` | `Color::Rgb(158, 206, 106)` | 選択済み `[✓]`・キュー件数・進捗 Gauge・完了モーダル |
| `accent.yellow` | `#E0AF68` | `ACCENT_YELLOW` | `Color::Rgb(224, 175, 104)` | ヘッダ不一致警告 `⚠`・上書き確認・インライン編集カーソル |
| `accent.red` | `#F7768E` | `ACCENT_RED` | `Color::Rgb(247, 118, 142)` | エラーモーダル・キャンセルヒント |
| `accent.purple` | `#BB9AF7` | `ACCENT_PURPLE` | `Color::Rgb(187, 154, 247)` | ディレクトリ表示 `▸ dir/`・拡張子フィルタタグ |

---

## 2. レイアウト・ウィジェット規約

### 画面分割 (`src/ui/mod.rs`)
- **縦構成**: `Header (Length(1))` / `Body (Fill(1))` / `Footer (Length(1))`
- **4 ペイン比率**:
  - 左ペイン（`1. File Browser`）: 横幅 `32%`
  - 右エリア: 横幅 `68%`（ペイン間に `spacing(1)`）
    - 右上段（高さ `52%`）: `2. Merge Queue (50%)` | `3. Settings (50%)`（`spacing(1)`）
    - 右下段（高さ `48%`）: `4. Preview (Head)`

### 枠線とフォーカス表現 (`theme::pane_block`)
- すべてのペインに `BorderType::Rounded` を使用します。
- フォーカス中のペインは枠線 `BORDER_FOCUSED`・タイトル `ACCENT_BLUE` (Bold)、非フォーカスペインは枠線 `BORDER_DEFAULT`・タイトル `FG_SECONDARY` とし、現在の操作対象を一目で判別できるようにしています。

### ポップアップモーダル (`theme::popup_block`, `src/ui/popup.rs`)
- 背面の文字透過を防ぐため、描画前に必ず `Clear` ウィジェットを適用します。
- `BG_SURFACE` 背景 + `BorderType::Rounded` + `Shadow::dark_shade().offset(Offset::new(2, 1))`（`ratatui 0.30` のドロップシャドウ）で奥行きを表現します。
- モーダル種別ごとに枠線・タイトルのアクセント色を使い分けます。
  - 上書き確認: `ACCENT_YELLOW`
  - 結合実行中: `ACCENT_BLUE`（進捗バーは `ACCENT_GREEN`）
  - 完了: `ACCENT_GREEN`
  - エラー: `ACCENT_RED`
  - ヘルプ: `ACCENT_CYAN`

---

## 3. UI 状態パターン

Penpot `03_Screen Templates`（Template H）のパターンに合わせ、各状態を統一された記号と色で表現しています。

| 状態 | 表現 | 適用箇所 |
| :--- | :--- | :--- |
| **Empty** | `∅` アイコン + `FG_MUTED` のガイドメッセージ | Browser（一致ファイルなし）、Queue（空）、Preview（未選択） |
| **Warning** | `⚠` アイコン + `ACCENT_YELLOW` | Header 不一致カウント、Queue 該当行、Preview 上部バナー |
| **Loading / Progress** | `Gauge` + 処理中ファイル名 + バイト数 + 経過時間 | 結合実行中モーダル |
| **Error** | `✗` アイコン + `ACCENT_RED` | Preview 読込エラー、Error モーダル |
