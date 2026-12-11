# kargui

Rust で書く、軽いネイティブ GUI フレームワーク（Windows 10/11・Linux・macOS。版は 0.7）。名前は「軽い」「Rust」「GUI」から。[English README](README.md)（この文の訳）。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/gallery-dark.png">
    <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/gallery-light.png" alt="kargui で書いた部品の見本のドッキングのページ。左に部品の一覧、右にファイル・編集・メモ・出力のパネルがタブのまとまりで並ぶ" width="720">
  </picture>
</p>

<p align="center"><sub>部品の見本（<code>examples/gallery</code>、Windows 11）。題の帯・ドッキングのパネル・部品は、どれも kargui が描いている。OS の明暗に合わせて変わる。</sub></p>

| 家計簿（`examples/expenses`） | カードの板（`examples/board`） | 設定（`examples/settings`） |
|:---:|:---:|:---:|
| <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/expenses.png" alt="家計簿。日付・分類・金額・メモの入力欄、合計、並べ替えられる表" width="260"> | <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/board.png" alt="カードの板。やること・作業中・済みの 3 列に、移せるカードが並ぶ" width="260"> | <img src="https://raw.githubusercontent.com/dikmri/kargui/main/docs/readme/settings.png" alt="暗い色の設定の窓。文字の入力欄、選択、スライダー、色の選択、スイッチ" width="260"> |

Tauri・egui・GPUI で同じアプリ（タスク帳）を作って比べた実験（[AI コーディングノートの実験レポート番外編](https://dikmri.github.io/ai-coding-notes/reports/rust-gui/)）から生まれた。3 つにはそれぞれ優れた所がある。egui は書きやすく、GPUI はメモリが少なく、Tauri は GPU が無い PC でも滑らかに描く。kargui はそれらを 1 つにまとめることを目指し、前回と同じ道具・同じ条件で測りながら作っている。作った過程は[実験レポート番外編 2](https://dikmri.github.io/ai-coding-notes/reports/kargui/)にまとめた。3 つのフレームワークと、その作者・貢献者から多くを学んだ。

## 特徴

- **即時モードの書き方。** 状態は自分の構造体に持ち、`view` で毎回画面全体を書く（egui と同じ書きやすさ）。
- **変わった所だけ描く。** 中で前の画面と比べ、既定の CPU の道で変わった所だけを描き直す。待機中は CPU を使わない。GPU の無い PC でも速い。
- **日本語入力。** 変換を確定する Enter で送信しない、変換中は値を変えない、文節ごとの下線、候補の窓を文字の真下に出す、焦点を移しても変換中の文字を失わない。
- **読み上げとキーボード。** AccessKit で全部の部品を UI オートメーションに渡す。名前の無い部品は記録で警告する。Tab で全部に届く。
- **説明が古くならない。** 公開項目すべてに説明と動く例があり、ガイドのコードも試験で動かす。API が変わったのにガイドを直していないと、検査で落ちる。

## 部品

見出し・ラベル（折り返し、大きさ、右寄せ）・ボタン・チェック・スイッチ・ダークモードのスイッチ・選択（segmented）・入力欄・スライダー・一覧（見えている行だけ作る、行の選択、行を id で区別）・スクロールの入れ物。並べ方は行・列・重ね・残りを分ける（2 回で決める配置）。写真は [docs/widgets.md](docs/widgets.md)。

```rust,no_run
use kargui::{App, Options, Ui};

struct Counter {
    count: u32,
}

impl App for Counter {
    fn view(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.label(format!("回数: {}", self.count));
            if ui.button("1 足す").clicked() {
                self.count += 1;
            }
        });
    }
}

fn main() {
    kargui::run(Options::new("数える"), Counter { count: 0 }).unwrap();
}
```

## 測った数字（タスク帳。前回の比べと同じ道具・同じ PC）

| 項目 | kargui（CPU の道） | Tauri・egui・GPUI の最良 | 目標 |
|---|---|---|---|
| 起動（空の一覧） | 42 ms | 344 ms（egui、glow） | 330 ms |
| メモリ（1 万件・待機） | 5.4 MB | 17.9 MB（GPUI） | 12.5 MB |
| スクロール中の 1 フレームの CPU（測定の道具） | 0.36 ms | 1.97 ms（egui） | 1.2 ms |
| 待機中の CPU | 0 | 0（egui） | 0.16% |
| 実行ファイルの大きさ | 1.0 MB | 6.7 MB（egui） | 4.5 MB |
| タスク帳の画面のコード | 198 行 | 316 行（egui） | 220 行 |

測定の道具は CPU の時間を 15.6 ms 単位で数えるので、1 ms 前後の 1 フレームの値は回ごとにばらつく。kargui 自身の時計では、スクロール中の 1 フレームの仕事は約 0.58 ms。

## 自分のアプリで使う

```powershell
cargo add kargui
```

最初のアプリの書き方は [ガイドの 1 章](docs/guide/ja/01-first-app.md)。Linux で組み立てるには `libfontconfig1-dev` と `pkg-config` が要る（下の「Linux と macOS」）。

## 動かし方

```powershell
cargo run --release -p taskbook-kargui -- --items 10000   # タスク帳（前回の比べと同じアプリ）
cargo run --release -p settings-kargui                    # 設定画面
cargo run --release -p reader-kargui                      # 長い文を読む画面
cargo run --release -p table-kargui                       # 1 万件の表
cargo run --release -p notepad-kargui                     # メモ帳（メニュー・ファイルのダイアログ・閉じる前の確認）
cargo run --release -p expenses-kargui                    # 家計簿（入力の格子・表・タブ・グラフ）
cargo run --release -p files-kargui                       # ファイルの閲覧（木の表示・仕切り・別の窓）
cargo run --release -p board-kargui                       # カードの板（ドラッグ＆ドロップと、代わりの「移す」メニュー）
cargo run --release -p gallery-kargui                     # 全部の部品を 1 部品 1 ページで（`-- --renderer gpu` で Direct3D 11）
```

記録は `logs/<アプリ>.log` に 1 行ずつ書く（時刻・出来事・引数・結果）。

```text
2026-11-21T12:17:48.204Z t_ms=1795263468204 app=kargui-table event=ready args="app=table items=10000" result="since_main_ms=34"
```

## 説明

- ガイド: [日本語](docs/guide/ja/README.md)（元）・[English](docs/guide/en/README.md)（訳）
- API: `cargo doc -p kargui --open`
- AI 向けの索引: [docs/llms.txt](docs/llms.txt)
- kargui の開発に加わる時: [AGENTS.md](AGENTS.md)

## 検査

```powershell
cargo test --workspace --exclude kargui-spike   # 単体の試験・説明とガイドと README の例
cargo run -p xtask -- check                      # 説明と例の割合・部品の写真・AI 向けの索引・ガイドの古さ
```

日本語入力の確かめは前面の窓へキー入力をまねるので、作者が席を外している間だけ走らせる（`tools/away-run.ps1`）。

### OS 別の品質確認

共通の試験台では、1.25・1.5・2 倍で、ダイアログ内の Tab 循環、IME の変換中と確定済みの値の違い、
閉じた後に読み上げへ渡すフォーカスを検査する。この試験は、OS の IME や読み上げソフト自体は操作しない。

| 環境 | 確認方法と範囲 |
|---|---|
| Windows | `cargo build --locked -p taskbook-kargui` の後、Windows PowerShell で `tools/ci/windows-uia.ps1` を実行する。UIA から入力欄とボタンを確認し、操作がアプリと UIA の木に反映されるかを調べる。キー入力や NVDA の読み上げ音声は対象外。 |
| Linux / WSLg | Wayland または X11 の表示が使える Linux でタスク帳を作り、`bash tools/ci/linux-window.sh wayland target/debug/taskbook-kargui logs/wayland.log` を実行する。X11 は `x11` に替える。接続先・表示・スクロールをログで判定する。CI は Weston 2 倍と Xvfb 1.5 倍を使う。 |
| macOS | [CI](.github/workflows/ci.yml) の `macos-window` 成果物を `bash tools/ci/check-macos-window.sh <展開先>` で検査する。AX 操作と別窓の開閉を確認し、ネイティブ IME と実際の倍率は観測結果を表示する。仮想 Mac の結果だけでは Retina 実機の合格にはしない。 |

実機では、125%・150%・200% の画面で入力欄に Tab で移り、日本語を変換する。最初の Enter で変換だけが
確定し、次の Enter で一度だけ送信すること、候補が変換中文字を隠さないことを確認する。
NVDA・Orca・VoiceOver では、部品の名前と役割、ダイアログ内のフォーカス循環と閉じた後の復帰を確認する。

### フレームの回帰計測

リポジトリの最上位で `cargo frame-bench` を実行する。1 万行の一覧を 32 px ずつ往復スクロールし、
26 行のコードへ 1 文字ずつ挿入・削除し、640×320 の外部サーフェスの 16×16 px を更新する。
窓・外部の計測ツール・別のチェックアウトは不要。800×480・倍率 1 の画面で、各シナリオを
32 フレームの準備運転の後、128 フレームずつ測る。

結果は `target/kargui-frame-bench.json`。変更前後で保存先を分けるには
`KARGUI_BENCH_OUTPUT`（相対パスはリポジトリの最上位から）を指定する。
短い動作確認では `KARGUI_BENCH_SAMPLES` を変更できる（1〜4096）。比較するときは、同じ PC・Rust・フォント・
サンプル数で `cargo frame-bench` を実行し、出力の OS・テキストバックエンドもそろえる。

- 時間はナノ秒。`runtime_frame_ns` は入力処理・ビュー・配置・描画リスト生成、
  `cpu_draw_ns` は差分計画と CPU 画素描画。`total_ns` は同じフレームの 2 区間の合計。
- `allocation_calls` と `requested_bytes` は別の走行で同じ 2 区間を計数する。再割り当ては新たに要求した
  サイズ全体を数え、常駐メモリは測らない。
- `repainted_pixels` は CPU が描き直した矩形の面積の合計。重なりは描いた回数分を数え、画素の移動は含めない。
  各指標の `p50` と `p95` は、小さい順に並べたサンプルの `ceil(サンプル数 × 0.50)` 番目と
  `ceil(サンプル数 × 0.95)` 番目（先頭を 1 番目とする）。

最適化付きの計測専用プロファイルを使う。OS の画面転送・待ち時間・GPU・外部の絵を作る処理は測らない。
実アプリの起動時間や表示遅延を測るものではなく、上の実機計測とは比較しない。

検索画面の見た目を比較するには、次のコマンドで比較元の再現（`before`）と試作（`after`）を開ける。
両方とも 560×360 の表示領域で行高を 24 論理ピクセルに揃え、50,000 件中 `Group 42` に一致する 500 件から先頭 200 件を表示対象にする。
見出しや操作欄の高さが異なるため、一度に見える行数は異なる。

```sh
cargo run --locked --profile frame-bench -p kargui --example design_compare -- --design before
cargo run --locked --profile frame-bench -p kargui --example design_compare -- --design after
cargo design-bench
```

`cargo design-bench` は両画面に同じスクロール操作を送り、`target/kargui-design-bench.json` に結果を保存する。
ウィンドウごとの計測は別に行う。Windows では例を同じプロファイルでビルドした後、
`tools/design-compare.ps1` を Windows PowerShell で実行すると、両方の窓の写真・初回提示までの時間・
待機時のプライベートバイトを記録できる。処理時間はアプリの開始から初回提示の通知までで、画面の走査完了ではない。

## 今の状態と今後

0.1 は最初の版。0.2 で、ふつうのデスクトップアプリに要る部品と仕組みの多くを足し、0.3 で Linux でも動くようにし、0.4 でドッキングと、題の帯・トレイ・通知・ハイコントラスト・既定のアイコンを足し、0.5 で macOS でも動くようにし、kargui が自分で出す文字を英語か日本語にし、長い文字の入力欄を速くした。0.6 では、実際のアプリ（コードエディターとウェブブラウザー）を書いて足りなかった物を足した。コード用の入力欄、閉じるボタン付きのタブ、kargui の外で描いた絵（動画・ウェブページ）を出す面、全画面、記号のキーの近道である（変わった所と、前の版から上げる時に直す所は [CHANGELOG.md](CHANGELOG.md)）。確かめとして、メモ帳・家計簿・ファイルの閲覧の 3 本を kargui だけで書き（`examples/notepad`・`examples/expenses`・`examples/files`）、書いて見つかった不足は kargui の側で直した。`examples/gallery` は、部品を 1 つずつページに分けて見せる。足すたびに、同じ道具で軽さが保たれているかを測る。

0.7 では、ウィンドウごとに配色や枠を指定できるようになった。一覧の見た目とスクロールを改善し、表の描画時のメモリ割り当てを減らした。

まだ無い主な物:

- **部品:** 書式付きの文字の編集（表示する `ui.rich_text` はある）
- **アプリの仕組み:** アプリ自身の文字を多言語にする仕組み（kargui が自分で出す文字は、OS に合わせて英語か日本語）
- **環境:** macOS は GitHub の Mac（Apple Silicon、倍率 1）で確かめただけで、手では確かめていない。Retina（2 倍）の画面でも確かめていない。GPU の道（既定ではない）では、まれに長い途切れが出る。読み上げはナレーターと Orca で確かめ、NVDA では確かめていない。アプリから再変換を始める仕組みが無い

### Linux と macOS

OS に頼る所は、いくつかのファイルにまとめてある。Windows は `platform.rs`・`gdi.rs`・`gpu.rs`・`text/dwrite.rs`・`wic.rs`（画像のファイルを読む）。Linux は `wayland.rs`・`x11.rs`・`linux.rs`（両方で分け合う物）・`portal.rs`（xdg-desktop-portal）と、X11 の日本語入力の `ime_dbus.rs`・`fcitx.rs`・`ibus.rs`。macOS は `macos.rs`・`mac_keys.rs`・`mac_notify.rs`（通知）。それ以外（部品・並べ方・描き方・試験台）はどの OS でも同じで、Windows 以外では文字を parley と swash で並べて描く。Linux で組み立てるには fontconfig の開発用ファイルが要る（Debian と Ubuntu では `libfontconfig1-dev` と `pkg-config`）。parley の中の fontique が、OS のフォントを探すのに fontconfig を使うため。送るたびに、Windows・Linux・macOS で試験を走らせる（GitHub Actions）。

Linux では、アプリが Wayland の窓を開く。Wayland の合成が無い時（か `KARGUI_BACKEND=x11` の時）は X11 の窓を開く。どちらも、CPU の絵を共有メモリで出し、倍率（Wayland は 1.5 倍などの中途半端な倍率、X11 は `Xft.dpi`）・マウス（2 回押し・3 回押し・ホイール・右クリック・ポインターの形）・キー（OS のキー配列を libxkbcommon で読む。動く時に読むので組み立てに開発用の部品は要らない。押し続けも）・OS のクリップボード（文字）・地元の日付と時刻・日本語入力（Wayland は text-input-v3、X11 は fcitx5 か IBus の D-Bus。変換中の文字と今変換している文節、文字の真下の候補の窓。fcitx5 と Mozc、IBus と Mozc で確かめた）・読み上げ（AT-SPI。accesskit_unix で、Windows と同じ木を渡す。Orca で確かめた）・ファイルのダイアログと OS の明暗の設定（xdg-desktop-portal）・2 つ目からの窓（`ui.window`）・ほかのアプリから引っ張ってきたファイル・合成が題の帯を描かない時（GNOME）に kargui が描く題の帯が動く。確かめたのは Hyprland・GNOME・XWayland の上と、Wayland の無い X11 のサーバー（Xvfb と Xorg、窓の管理役は openbox）。

macOS（Apple Silicon）では、アプリが AppKit の窓を開く。CPU の絵を Core Animation で出し、マウスとトラックパッド・キー・日本語入力（NSTextInputClient。変換中の文字と候補の窓。macOS の日本語入力で確かめた）・クリップボード・ファイルのダイアログ（NSOpenPanel・NSSavePanel）・読み上げ（accesskit_macos）・2 つ目からの窓・ほかのアプリから引っ張ってきたファイル・OS の言語と明暗とコントラストの設定・アプリのメニュー（隠す・終了）・メニューバーのトレイの項目（NSStatusItem）・通知（UNUserNotificationCenter。アプリが .app の束の時だけ）・OS の窓のボタンを残して kargui が描く題の帯（`Options::custom_title_bar`）が動く。確かめたのは GitHub の Mac の上で、見本を本物のマウスとキーの知らせで操作した。

0.x の間は API が変わることがある。変わった所は [CHANGELOG.md](CHANGELOG.md) に書く。

## ライセンス

MIT（[LICENSE](LICENSE)）。
