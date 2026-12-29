"""Ephemeral GTK view. Only the Rust host handles plugins and credentials."""
import json
import sys
import os
import threading

import gi
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gtk, GLib, WebKit2

window = Gtk.Window(title="Snapling")
window.set_default_size(640, 516)
window.set_size_request(460, 360)
window.set_position(Gtk.WindowPosition.CENTER)
window.connect("destroy", lambda *_: Gtk.main_quit())
manager = WebKit2.UserContentManager()
manager.register_script_message_handler("snapling")
view = WebKit2.WebView(web_context=WebKit2.WebContext.new_ephemeral(),
                       user_content_manager=manager)
view.get_settings().set_enable_developer_extras(False)
window.add(view)

def policy(_, decision, kind):
    if kind == WebKit2.PolicyDecisionType.NEW_WINDOW_ACTION:
        decision.ignore()
        return True
    if kind == WebKit2.PolicyDecisionType.NAVIGATION_ACTION:
        if decision.get_navigation_action().get_request().get_uri() != "about:blank":
            decision.ignore()
            return True
    return False

capture_seq = None

def send(_, message):
    global capture_seq
    raw = message.get_js_value().to_string()
    req = json.loads(raw)
    if req["action"] == "quit":
        Gtk.main_quit()
        return
    if req["action"] == "capture":
        capture_seq = req["seq"]
        window.hide()
        window.get_display().flush()
    print(json.dumps(req, ensure_ascii=True), flush=True)

def deliver(line):
    global capture_seq
    if capture_seq is not None and json.loads(line).get("seq") == capture_seq:
        capture_seq = None
        window.show_all()
        window.present()
    view.evaluate_javascript("window.reply(" + line + ")", -1, None, None, None, None, None)
    return False

def listen():
    # Use a separate file object, so interpreter shutdown cannot block on stdin.
    for line in source:
        GLib.idle_add(deliver, line)
    GLib.idle_add(Gtk.main_quit)

manager.connect("script-message-received::snapling", send)
view.connect("decide-policy", policy)
view.connect("context-menu", lambda *_: True)
source = os.fdopen(os.dup(0), "r", encoding="utf-8")
view.load_html(json.loads(source.readline())[0], "about:blank")
threading.Thread(target=listen, daemon=True).start()
window.show_all()
view.grab_focus()
Gtk.main()
