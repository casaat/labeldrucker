//! Text fields that work with the on-screen keyboard in mobile browsers.
//!
//! iOS opens the keyboard only for an input focused by the tap itself, and
//! egui (drawing everything on a canvas) focuses its hidden input a frame
//! later, so on iPhones tapping a text field showed no keyboard. On touch
//! devices in the browser [`text_edit`] therefore lays a real HTML
//! `<textarea>`/`<input>` over the (non-interactive) egui field and keeps
//! both in sync. Everywhere else it is just egui's `TextEdit`.

use eframe::egui;

/// A text field. `make` builds the egui `TextEdit` for `text` (with `hint`
/// as its hint text); `key` identifies the field across frames;
/// `multiline` picks `<textarea>` over `<input>`.
pub fn text_edit<'t>(
    ui: &mut egui::Ui,
    key: &'static str,
    text: &'t mut String,
    multiline: bool,
    hint: &str,
    make: impl FnOnce(&'t mut String) -> egui::TextEdit<'t>,
) -> egui::Response {
    #[cfg(target_arch = "wasm32")]
    if web::touch_device() {
        return web::overlay(ui, key, text, multiline, hint, make);
    }
    let _ = (key, multiline);
    ui.add(make(text).hint_text(hint))
}

/// In the browser: an invisible text field over `rect` (the label preview),
/// so tapping the label opens the keyboard and typing changes `text` right
/// there. Returns whether that field has the keyboard. Elsewhere: nothing.
pub fn direct_input(ui: &mut egui::Ui, key: &'static str, text: &mut String, rect: egui::Rect) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        return web::direct(ui, key, text, rect);
    }
    #[allow(unreachable_code)]
    {
        let _ = (ui, key, text, rect);
        false
    }
}

/// Take the keyboard away from field `key` (browser only).
pub fn blur(key: &'static str) {
    #[cfg(target_arch = "wasm32")]
    web::blur(key);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = key;
}

/// Call at the start of each frame.
pub fn begin_frame(_ctx: &egui::Context) {
    #[cfg(target_arch = "wasm32")]
    web::begin_frame(_ctx.input(|i| i.pointer.any_pressed()));
}

/// Call at the end of each frame: hides the overlays of fields not shown.
pub fn end_frame(_ctx: &egui::Context) {
    #[cfg(target_arch = "wasm32")]
    web::end_frame();
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::egui;
    use std::cell::{Cell, RefCell};
    use std::collections::{HashMap, HashSet};
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    struct Field {
        el: web_sys::HtmlElement,
        multiline: bool,
        style_key: String,
        _on_event: Closure<dyn FnMut(web_sys::Event)>,
    }

    thread_local! {
        static TOUCH: Cell<Option<bool>> = const { Cell::new(None) };
        static FIELDS: RefCell<HashMap<&'static str, Field>> = RefCell::new(HashMap::new());
        static USED: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
    }

    /// Where the label's field sits while it has the keyboard: at the very top.
    /// iPhones scroll the page until the field being typed into is well above
    /// the keyboard; over the label that pushed the label itself out of view.
    /// Touches go through it to the app. Same values as in `web/index.html`.
    const PINNED: [(&str, &str); 7] = [
        ("position", "fixed"),
        ("left", "0px"),
        ("top", "0px"),
        ("width", "100px"),
        ("height", "20px"),
        ("pointer-events", "none"),
        ("display", "block"),
    ];

    pub fn touch_device() -> bool {
        TOUCH.with(|t| {
            let v = t.get().unwrap_or_else(|| web_sys::window().is_some_and(|w| w.navigator().max_touch_points() > 0));
            t.set(Some(v));
            v
        })
    }

    /// `touched`: the app itself was touched (not a field, which lies above
    /// it). Then typing is over: the field lets go of the keyboard. On iPhones
    /// it kept it, and the page kept scrolling back to a field scrolled away.
    pub fn begin_frame(touched: bool) {
        USED.with(|u| u.borrow_mut().clear());
        if touched {
            FIELDS.with(|f| {
                // Typing into the label stays on while its settings are
                // tapped; it ends with "Fertig" or the keyboard's own key.
                for (key, field) in f.borrow().iter() {
                    if *key != "label-direct" && is_focused(&field.el) {
                        let _ = field.el.blur();
                    }
                }
            });
        }
    }

    pub fn end_frame() {
        USED.with(|used| {
            let used = used.borrow();
            FIELDS.with(|f| {
                for (key, field) in f.borrow().iter() {
                    // A field no longer shown at all also gives up the keyboard.
                    if !used.contains(key) {
                        hide(&field.el);
                        if is_focused(&field.el) {
                            let _ = field.el.blur();
                        }
                    }
                }
            });
        });
    }

    fn hide(el: &web_sys::HtmlElement) {
        let _ = el.style().set_property("display", "none");
    }

    fn is_focused(el: &web_sys::HtmlElement) -> bool {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .is_some_and(|a| {
                let a: &wasm_bindgen::JsValue = a.as_ref();
                let e: &wasm_bindgen::JsValue = el.as_ref();
                a == e
            })
    }

    fn value(f: &Field) -> String {
        if f.multiline {
            f.el.unchecked_ref::<web_sys::HtmlTextAreaElement>().value()
        } else {
            f.el.unchecked_ref::<web_sys::HtmlInputElement>().value()
        }
    }

    fn set_value(f: &Field, v: &str) {
        if f.multiline {
            f.el.unchecked_ref::<web_sys::HtmlTextAreaElement>().set_value(v);
        } else {
            f.el.unchecked_ref::<web_sys::HtmlInputElement>().set_value(v);
        }
    }

    fn create(ctx: &egui::Context, multiline: bool, hint: &str) -> Option<Field> {
        let doc = web_sys::window()?.document()?;
        let el: web_sys::HtmlElement = doc.create_element(if multiline { "textarea" } else { "input" }).ok()?.unchecked_into();
        let _ = el.set_attribute("placeholder", hint);
        let _ = el.set_attribute("autocomplete", "off");
        let _ = el.set_attribute("spellcheck", "false");
        if !multiline {
            let _ = el.set_attribute("type", "text");
            let _ = el.set_attribute("enterkeyhint", "done");
            let _ = el.set_attribute("autocapitalize", "off");
            let _ = el.set_attribute("autocorrect", "off");
        }
        let s = el.style();
        for (k, v) in [
            ("position", "absolute"),
            ("display", "none"),
            ("z-index", "5"),
            ("box-sizing", "border-box"),
            ("margin", "0"),
            ("border-width", "1px"),
            ("border-style", "solid"),
            ("border-radius", "4px"),
            ("outline", "none"),
            ("resize", "none"),
            ("-webkit-appearance", "none"),
            // 16 px or more: iOS does not zoom in on focus.
            ("font", if multiline { "17px system-ui, -apple-system, sans-serif" } else { "16px system-ui, -apple-system, sans-serif" }),
            ("line-height", "1.3"),
        ] {
            let _ = s.set_property(k, v);
        }
        // Repaint on typing (the canvas sees none of these events); Enter
        // in a one-line field closes the keyboard.
        let ctx = ctx.clone();
        let target = el.clone();
        let on_event = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            if !multiline && e.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|k| k.key() == "Enter") {
                let _ = target.blur();
            }
            // The last text stays; tapping in selects it, so typing replaces it.
            if e.type_() == "focus" {
                if multiline {
                    target.unchecked_ref::<web_sys::HtmlTextAreaElement>().select();
                } else {
                    target.unchecked_ref::<web_sys::HtmlInputElement>().select();
                }
            }
            ctx.request_repaint();
        });
        for ev in ["input", "focus", "blur", "keydown"] {
            let _ = el.add_event_listener_with_callback(ev, on_event.as_ref().unchecked_ref());
        }
        doc.body()?.append_child(&el).ok()?;
        Some(Field { el, multiline, style_key: String::new(), _on_event: on_event })
    }

    fn css(c: egui::Color32) -> String {
        format!("rgba({},{},{},{:.3})", c.r(), c.g(), c.b(), f32::from(c.a()) / 255.0)
    }

    pub fn blur(key: &'static str) {
        FIELDS.with(|f| {
            if let Some(field) = f.borrow().get(key) {
                let _ = field.el.blur();
            }
        });
    }

    pub fn direct(ui: &mut egui::Ui, key: &'static str, text: &mut String, rect: egui::Rect) -> bool {
        USED.with(|u| u.borrow_mut().insert(key));
        let ctx = ui.ctx().clone();
        let (typed, focused) = FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            if !f.contains_key(key) {
                // One line: the keyboard's Enter key ends typing instead of
                // adding a line break (which pushed capitals off centre).
                if let Some(mut field) = create(&ctx, false, "") {
                    // Nothing of the field shows: the label itself is the view.
                    let s = field.el.style();
                    for (k, v) in [
                        ("background", "transparent"),
                        ("color", "transparent"),
                        ("caret-color", "transparent"),
                        ("border-color", "transparent"),
                        ("-webkit-tap-highlight-color", "transparent"),
                    ] {
                        let _ = s.set_property(k, v);
                    }
                    // `web/index.html` moves it to the top of the page before
                    // it gets the keyboard, see `PINNED`.
                    let _ = field.el.set_attribute("data-pin", "");
                    field.style_key = "direct".to_string();
                    f.insert(key, field);
                }
            }
            let Some(field) = f.get(key) else { return (None, false) };
            let focused = is_focused(&field.el);
            let typed = if focused {
                let v = value(field);
                (v != *text).then_some(v)
            } else {
                if value(field) != *text {
                    set_value(field, text);
                }
                None
            };
            (typed, focused)
        });
        if let Some(v) = typed {
            *text = v;
        }
        let shown = rect.intersect(ui.clip_rect());
        let popup = egui::Popup::is_any_open(&ctx);
        FIELDS.with(|f| {
            let f = f.borrow();
            let Some(field) = f.get(key) else { return };
            if !focused && (popup || shown.width() < 24.0 || shown.height() < 12.0) {
                hide(&field.el);
                return;
            }
            let Some(canvas) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("app")) else {
                return;
            };
            let b = canvas.get_bounding_client_rect();
            let scale = b.width() as f32 / ctx.screen_rect().width().max(1.0);
            let s = field.el.style();
            if focused {
                for (k, v) in PINNED {
                    let _ = s.set_property(k, v);
                }
                return;
            }
            let _ = s.set_property("position", "absolute");
            let _ = s.set_property("pointer-events", "auto");
            let _ = s.set_property("left", &format!("{}px", b.left() as f32 + shown.left() * scale));
            let _ = s.set_property("top", &format!("{}px", b.top() as f32 + shown.top() * scale));
            let _ = s.set_property("width", &format!("{}px", shown.width().max(24.0) * scale));
            let _ = s.set_property("height", &format!("{}px", shown.height().max(12.0) * scale));
            let _ = s.set_property("display", "block");
        });
        focused
    }

    pub fn overlay<'t>(
        ui: &mut egui::Ui,
        key: &'static str,
        text: &'t mut String,
        multiline: bool,
        hint: &str,
        make: impl FnOnce(&'t mut String) -> egui::TextEdit<'t>,
    ) -> egui::Response {
        USED.with(|u| u.borrow_mut().insert(key));
        let ctx = ui.ctx().clone();
        // Sync first: what was typed since the last frame goes into `text`.
        let typed = FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            if !f.contains_key(key) {
                if let Some(field) = create(&ctx, multiline, hint) {
                    f.insert(key, field);
                }
            }
            let field = f.get(key)?;
            if is_focused(&field.el) {
                let v = value(field);
                (v != *text).then_some(v)
            } else {
                if value(field) != *text {
                    set_value(field, text);
                }
                None
            }
        });
        let changed = typed.is_some();
        if let Some(v) = typed {
            *text = v;
        }
        let clip = ui.clip_rect();
        let visuals = ui.visuals().clone();
        // Lay out and paint the egui field as usual, but without letting egui
        // take focus: the HTML field on top handles touches and typing.
        let mut response = ui.add(make(text).hint_text(hint).interactive(false));
        if changed {
            response.mark_changed();
        }

        // Full-width fields can reach past the clip rect sideways: what
        // counts is the visible part, and that the field shows its full height.
        let shown = response.rect.intersect(clip);
        let whole = shown.height() >= response.rect.height() - 1.0 && shown.width() >= 24.0;
        let rect = if whole { shown } else { response.rect };
        let popup = egui::Popup::is_any_open(&ctx);
        let focused = FIELDS.with(|f| f.borrow().get(key).is_some_and(|field| is_focused(&field.el)));
        // While typing, never hide the field (that would close the keyboard).
        // No scrolling back to it: that fought the user scrolling away (the
        // text field now sits at the top, above the keyboard anyway).
        let visible = focused || (whole && !popup);
        FIELDS.with(|f| {
            let mut f = f.borrow_mut();
            let Some(field) = f.get_mut(key) else { return };
            if !visible {
                hide(&field.el);
                return;
            }
            // egui points to CSS pixels, relative to the canvas.
            let Some(canvas) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("app")) else {
                return;
            };
            let b = canvas.get_bounding_client_rect();
            let scale = b.width() as f32 / ctx.screen_rect().width().max(1.0);
            let s = field.el.style();
            let _ = s.set_property("left", &format!("{}px", b.left() as f32 + rect.left() * scale));
            let _ = s.set_property("top", &format!("{}px", b.top() as f32 + rect.top() * scale));
            let _ = s.set_property("width", &format!("{}px", rect.width() * scale));
            let _ = s.set_property("height", &format!("{}px", rect.height() * scale));
            let _ = s.set_property("display", "block");
            let pad = if multiline { "4px 6px" } else { "0 6px" };
            let key = format!(
                "{}{}{}{}",
                css(visuals.extreme_bg_color),
                css(visuals.text_color()),
                css(visuals.widgets.inactive.bg_stroke.color),
                css(visuals.selection.stroke.color)
            );
            if field.style_key != key {
                let _ = s.set_property("background", &css(visuals.extreme_bg_color));
                let _ = s.set_property("color", &css(visuals.text_color()));
                let _ = s.set_property("border-color", &css(visuals.widgets.inactive.bg_stroke.color));
                let _ = s.set_property("caret-color", &css(visuals.selection.stroke.color));
                let _ = s.set_property("padding", pad);
                field.style_key = key;
            }
        });
        response
    }
}
