<!-- covers: Ui::surface Surface Surface::new Surface::size Surface::set Surface::update SurfaceView::events SurfaceView::size SurfaceView::pixel_size SurfaceView::scale SurfaceView::has_focus SurfaceView::cursor SurfaceView::ime SurfaceView::height SurfaceEvent PointerButton Cursor Harness::move_to Harness::click_button Ui::set_fullscreen Ui::is_fullscreen Ui::clipboard_text Ui::set_clipboard_text sig=b8f8f0fe5d3d274e -->
# 外の絵を描く面・全画面・クリップボード

## 外の絵を描く面

動画・ウェブページ・エミュレーターの画面のように、kargui の外で作った画素を窓に出す時は `ui.surface(&面)` を使います。面（`Surface`）は画素を持つ入れ物で、複製しても同じ画素を指します。ほかのスレッドから書けるので、絵を作るスレッドに複製を渡し、書いたら `Waker::wake` で窓を起こします。

```rust
use kargui::{App, IRect, Surface, Ui};

struct Player {
    screen: Surface,
}

impl App for Player {
    fn view(&mut self, ui: &mut Ui) {
        let view = ui.surface(&self.screen).label("動画");
        if let Some((w, h)) = view.pixel_size() {
            // 次の絵を w × h 画素で作る（ここでは灰色で塗るだけ）
            self.screen.update(w, h, &[IRect::new(0, 0, w as i32, h as i32)], |px| px.fill(0xff30_3030));
        }
    }
}
# let mut h = kargui::test::Harness::new(Player { screen: Surface::new() });
# h.frame();
# assert!(h.app().screen.size().0 > 0);
```

- 画素は `u32` の `0xAARRGGBB`（色に不透明度を掛けた値）で、左上から行ごとに並べます。Wayland と X11 の `ARGB8888`、Windows の 32 ビットの絵と同じ並びです。
- 面は窓の画素と 1 対 1 で、左上から描きます。`pixel_size()` が描くべき大きさ（画面の画素）、`size()` が論理ピクセル、`scale()` が倍率です。最初に描くまでは `None` です。描く場所が変わると（窓を開いた時、窓の大きさを変えた時）kargui がもう 1 フレーム回すので、入力が無くても次のビューで新しい大きさが分かります。
- `update(幅, 高さ, &[書いた範囲], |画素| …)` は、書いた範囲だけを描き直します。キャレットが点滅するだけなら、描き直すのもその周りだけです。大きさが変わると、画素は透明に戻り、全部を描き直します。全部を置き換える時は `set(幅, 高さ, &画素)` が短く書けます。
- 面は残りの場所に広がります。大きさを決める時は `.width(..)`・`.height(..)` を使います。

## 面の上の入力

面の上の入力は、OS から届いたままの形で `events()` に入ります。位置は面の左上からの論理ピクセルです。

```rust
use kargui::{PointerButton, SurfaceEvent};
# let screen = kargui::Surface::new();
# kargui::test::example(|ui| {
let view = ui.surface(&screen).label("ゲーム");
for e in view.events() {
    match e {
        SurfaceEvent::PointerDown { x, y, button: PointerButton::Middle, .. } => println!("真ん中で押した {x},{y}"),
        SurfaceEvent::Wheel { dy, notches, .. } => println!("ホイール {dy}（刻み {notches:?}）"),
        SurfaceEvent::KeyDown { code, text, .. } => println!("キー {code} 「{text}」"),
        SurfaceEvent::KeyUp { code, .. } => println!("離した {code}"),
        _ => {}
    }
}
# });
```

- ポインターは、乗っている間の動き（`PointerMove`）、離れた時（`PointerLeave`）、どのボタンも押した・離した（`PointerDown`・`PointerUp`。左・真ん中・右・戻る・進む）が届きます。面の上で押したボタンを離すまでは、面の外へ出ても届きます。
- ホイールは `dx`・`dy` が論理ピクセルで、下へ・右へが正です。刻みのあるホイールなら `notches` に刻みの数が入ります。Shift を押していても横にはしません（横にするかは面の中の物が決めます）。
- キーは、面に焦点がある時に、押した（`KeyDown`）と離した（`KeyUp`）の両方が届きます。`code` は物理的なキーの番号（Linux は evdev、Windows は走査コード、macOS は仮想キーコード）、`text` は打った文字です。同じキーは `Ui::shortcut` にも届くので、アプリが使う近道は面へ渡さずに除いてください。
- 面を押すと焦点が移り、`FocusIn` が届きます。焦点がほかへ移るか、窓が後ろへ回ると `FocusOut` です。面は Tab も自分で受けます。コードの欄と同じく、Esc の直後の Tab で面から出ます。
- メニューなどの浮き出しが面に重なっている間は、外を押すと浮き出しが閉じるだけで、その押下は面へ届きません。ダイアログを開いている間は、面に入力は届きません。

ポインターの形は `.cursor(Cursor::Pointer)` のように決めます。名前は CSS と同じです（`Text`・`Grab`・`NotAllowed`・`Hidden` など）。

日本語入力を使う時（面の中に入力欄がある時）は、`.ime(Some(キャレットの四角))` を渡します。面に焦点がある間は IME が入り、候補の窓がキャレットの横に出ます。変換中の文字は `ImePreedit`、確定した文字は `ImeCommit` で届くので、面の中で描いてください。入力欄の外では `None` を渡します。

```rust
use kargui::Rect;
# let screen = kargui::Surface::new();
# let editing = true;
# kargui::test::example(|ui| {
let caret = editing.then(|| Rect::new(40.0, 12.0, 1.0, 18.0));
ui.surface(&screen).cursor(kargui::Cursor::Text).ime(caret);
# });
```

試験では、`h.move_to(x, y)` でポインターを動かし、`h.click_button(名前, PointerButton::Middle)` で左以外のボタンを押せます。`h.click`・`h.press`・`h.type_text`・`h.scroll` も、面には OS から届いた形で渡ります。

```rust
use kargui::{App, PointerButton, Surface, SurfaceEvent, Ui};
use kargui::test::Harness;

struct Page {
    screen: Surface,
    middle: usize,
}

impl App for Page {
    fn view(&mut self, ui: &mut Ui) {
        for e in ui.surface(&self.screen).label("ページ").events() {
            if let SurfaceEvent::PointerDown { button: PointerButton::Middle, .. } = e {
                self.middle += 1;
            }
        }
    }
}

let mut h = Harness::new(Page { screen: Surface::new(), middle: 0 });
h.click_button("ページ", PointerButton::Middle);
assert_eq!(h.app().middle, 1);
```

## 全画面

`ui.set_fullscreen(true)` で窓を画面いっぱいにし（枠も消えます）、`false` で戻します。今の状態は `ui.is_fullscreen()` で聞きます。利用者が OS の操作で全画面を出入りした時も、`is_fullscreen` はそれに合わせます。

```rust
# kargui::test::example(|ui| {
if ui.button("全画面").clicked() {
    let on = !ui.is_fullscreen();
    ui.set_fullscreen(on);
}
# });
```

## クリップボード

入力欄は自分で写して貼ります。面の中身のように kargui が見ていない物は、`ui.set_clipboard_text(文字)` で写し、`ui.clipboard_text()` で読みます。

```rust
# kargui::test::example(|ui| {
if ui.button("リンクを写す").clicked() {
    ui.set_clipboard_text("https://example.com/");
}
let pasted = ui.clipboard_text();
# let _ = pasted;
# });
```
