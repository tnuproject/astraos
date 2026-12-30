#!/usr/bin/env python3
"""The dress of Android's keyboard (LatinIME) in astraOS: plates like those of the control centre, our symbols, the pink one
for what is done with the words. Writes src/main/res; run it again when something here is different.
(anydpi: what is laid over something counts only if it suits the screen at least as well.)"""
import pathlib, re
H = pathlib.Path(__file__).resolve().parent; R = H / "src/main/res"; D = R / "drawable-anydpi"; NS = 'xmlns:android="http://schemas.android.com/apk/res/android"'
GROUND, KEY, SIDE, PRESSED, PINK, DEEP = "#FF151317", "#FF3C3A40", "#FF29272C", "#FF5A575F", "#FFFF0084", "#FFC70067"
def put(n, s): (D / f"{n}.xml").write_text('<?xml version="1.0" encoding="utf-8"?>\n' + s + "\n")
def plate(c, r=9, x=2.5, y=3.5, size=""): return f'<layer-list {NS}><item android:left="{x}dp" android:right="{x}dp" android:top="{y}dp" android:bottom="{y}dp"><shape android:shape="rectangle"><solid android:color="{c}" /><corners android:radius="{r}dp" />{size}</shape></item></layer-list>'
def main():
    D.mkdir(parents=True, exist_ok=True); (R / "values").mkdir(exist_ok=True)
    for f in D.glob("*.xml"): f.unlink()
    for n, c in {"key": KEY, "side": SIDE, "pressed": PRESSED}.items(): put(f"plate_{n}", plate(c))
    both = lambda a, b: f'<selector {NS}><item android:state_pressed="true" android:drawable="@drawable/{a}" /><item android:drawable="@drawable/{b}" /></selector>'
    on = '<item android:state_active="true" android:state_pressed="true" android:drawable="@drawable/btn_keyboard_key_active_pressed_lxx_light" /><item android:state_active="true" android:drawable="@drawable/btn_keyboard_key_active_lxx_light" />'
    put("btn_keyboard_key_lxx_light", f'<selector {NS}>{on}<item android:state_empty="true" android:drawable="@android:color/transparent" /><item android:state_pressed="true" android:drawable="@drawable/plate_pressed" /><item android:state_checkable="true" android:drawable="@drawable/plate_side" /><item android:drawable="@drawable/plate_key" /></selector>')
    put("btn_keyboard_key_functional_lxx_light", both("plate_pressed", "plate_side")); put("btn_keyboard_spacebar_lxx_light", both("plate_pressed", "plate_key"))
    size = '<size android:width="42dp" android:height="42dp" />'
    for n, c in {"active": PINK, "active_pressed": DEEP}.items(): put(f"btn_keyboard_key_{n}_lxx_light", plate(c, 21, 2, 2, size))
    put("btn_keyboard_key_popup_selected_lxx_light", plate(PINK, 9, 2, 2)); put("btn_keyboard_key_popup_lxx_light", f'<selector {NS}><item android:state_pressed="true" android:drawable="@drawable/btn_keyboard_key_popup_selected_lxx_light" /><item android:drawable="@android:color/transparent" /></selector>')
    for n in ("keyboard_key_feedback_background", "keyboard_key_feedback_more_background", "keyboard_popup_panel_background"): put(n + "_lxx_light", f'<shape {NS} android:shape="rectangle"><solid android:color="#FF4A474F" /><corners android:radius="13dp" /><stroke android:width="1dp" android:color="#22FFFFFF" /></shape>')
    put("keyboard_suggest_strip_lxx_light", f'<shape {NS} android:shape="rectangle"><solid android:color="{GROUND}" /></shape>'); put("suggestions_strip_divider_lxx_light", f'<shape {NS} android:shape="rectangle"><size android:width="1dp" android:height="20dp" /><solid android:color="#26FFFFFF" /></shape>')
    put("keyboard_background_lxx_light", f'<shape {NS} android:shape="rectangle"><solid android:color="{GROUND}" /></shape>')
    syms = {n + {"r": "", "b": ".bold", "f": ".fill"}.get(w, "." + w): d for n, w, d in (l.split("\t") for l in (H.parents[2] / "assets/symbols.txt").read_text().split("\n") if l.count("\t") == 2)}
    for n, s in {"shift": "arrow-fat-up", "shift_locked": "arrow-fat-line-up.fill", "delete": "backspace", "return": "arrow-elbow-down-left.bold", "done": "check.bold", "go": "arrow-right.bold", "next": "arrow-right.bold", "previous": "arrow-left.bold", "search": "magnifying-glass.bold", "send": "paper-plane-tilt.fill", "tab": "arrow-line-right", "settings": "gear-six", "language_switch": "globe", "smiley": "smiley", "voice": "microphone", "voice_off": "microphone-slash"}.items():
        path = syms[s].strip(); assert re.fullmatch(r"[\sMmLlHhVvCcSsQqTtAaZz0-9.,eE+-]+", path), s
        put(f"sym_keyboard_{n}_lxx_light", f'<vector {NS} android:width="24dp" android:height="24dp" android:viewportWidth="256" android:viewportHeight="256"><path android:fillColor="#FFFFFFFF" android:pathData="{path}" /></vector>')
    put("sym_keyboard_space_lxx_light", f'<shape {NS}><size android:width="24dp" android:height="4dp" /><solid android:color="#00000000" /></shape>')
    c = {"key_text_color": "#FFFFFF", "key_functional_text_color": "#FFFFFF", "key_text_inactive_color": "#80FFFFFF", "key_hint_letter_color": "#80FFFFFF", "language_on_spacebar_text_color": "#A0FFFFFF", "highlight_color": PINK, "auto_correct_color": "#FFFFFF", "typed_word_color": "#D9FFFFFF", "suggested_word_color": "#B3FFFFFF", "gesture_trail_color": PINK, "sliding_key_input_preview_color": "#B3FF0084", "key_background": KEY, "key_background_pressed": PRESSED, "suggested_word_background_selected": "#26FFFFFF", "gesture_floating_preview_color": "#E629272C", "emoji_tab_page_indicator_background": SIDE}
    (R / "values/values.xml").write_text('<?xml version="1.0" encoding="utf-8"?>\n<resources>\n' + "".join(f'    <color name="{k}_lxx_light">{v}</color>\n' for k, v in c.items()) + "</resources>\n")
if __name__ == "__main__": main()
